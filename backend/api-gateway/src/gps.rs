use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use chrono::{DateTime, Duration, Utc};
use mineraproof_trust_core::{canonicalize, sha256_hex};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction, postgres::PgRow};
use uuid::Uuid;

use super::{ApiError, AppState, AuthContext, UserRole, authorize, postgres};

const MAX_POINTS: usize = 30_000;
const MAX_ACCURACY_M: f64 = 100.0;
const MAX_SPEED_M_PER_S: f64 = 40.0; // 144 km/h: an upper limit for evidence, not a legal speed limit.
const EARTH_RADIUS_M: f64 = 6_371_008.8;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/lots/{id}/gps/route",
            get(get_route)
                .post(plan_route)
                .layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route("/api/v1/lots/{id}/gps/assess", post(assess_route))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRequest {
    driver_user_id: Uuid,
    coordinates: Vec<[f64; 2]>,
    starts_at_utc: String,
    ends_at_utc: String,
    corridor_m: i32,
    max_gap_seconds: i32,
    route_sig: String,
}

fn parse_utc(value: &str) -> Result<DateTime<Utc>, ApiError> {
    if value.len() > 32 || !value.ends_with('Z') {
        return Err(ApiError::unprocessable("INVALID_GPS_ROUTE_WINDOW"));
    }
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.with_timezone(&Utc))
        .map_err(|_| ApiError::unprocessable("INVALID_GPS_ROUTE_WINDOW"))
}

fn pool(state: &AppState) -> Result<&PgPool, ApiError> {
    state.pool.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_REQUIRED",
            Value::Null,
        )
    })
}

async fn lock_lot(
    tx: &mut Transaction<'_, Postgres>,
    lot_id: Uuid,
    auth: &AuthContext,
    actor: Uuid,
    write: bool,
) -> Result<(Option<Uuid>, Option<Uuid>), ApiError> {
    let operator_org = if auth.role == UserRole::MineOperator {
        Some(postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?)
    } else {
        None
    };
    let sql = if write {
        "select driver_user_id,gps_route_plan_id from public.lots where id=$1 and org_id=$2 for update"
    } else {
        "select driver_user_id,gps_route_plan_id from public.lots
         where id=$1 and (($2::uuid is not null and org_id=$2) or ($2 is null and driver_user_id=$3)) for share"
    };
    let mut query = sqlx::query(sql).bind(lot_id).bind(operator_org);
    if !write {
        query = query.bind(actor);
    }
    let row = query
        .fetch_optional(&mut **tx)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::forbidden("GPS_ROUTE_NOT_AUTHORIZED"))?;
    Ok((
        row.try_get("driver_user_id").map_err(ApiError::internal)?,
        row.try_get("gps_route_plan_id")
            .map_err(ApiError::internal)?,
    ))
}

async fn load_plan(tx: &mut Transaction<'_, Postgres>, plan: Uuid) -> Result<PgRow, ApiError> {
    sqlx::query(
        "select id,driver_user_id,coordinates,starts_at_utc,ends_at_utc,
                corridor_m,max_gap_seconds,plan_sha256::text,created_at
         from public.gps_route_plans where id=$1",
    )
    .bind(plan)
    .fetch_one(&mut **tx)
    .await
    .map_err(ApiError::internal)
}

fn plan_json(row: &PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
        "driver_user_id":row.try_get::<Uuid,_>("driver_user_id").map_err(ApiError::internal)?,
        "coordinates":row.try_get::<Value,_>("coordinates").map_err(ApiError::internal)?,
        "starts_at_utc":row.try_get::<DateTime<Utc>,_>("starts_at_utc").map_err(ApiError::internal)?,
        "ends_at_utc":row.try_get::<DateTime<Utc>,_>("ends_at_utc").map_err(ApiError::internal)?,
        "corridor_m":row.try_get::<i32,_>("corridor_m").map_err(ApiError::internal)?,
        "max_gap_seconds":row.try_get::<i32,_>("max_gap_seconds").map_err(ApiError::internal)?,
        "plan_sha256":row.try_get::<String,_>("plan_sha256").map_err(ApiError::internal)?,
    }))
}

async fn route_json(
    tx: &mut Transaction<'_, Postgres>,
    lot: Uuid,
    plan: Uuid,
    driver: Option<Uuid>,
) -> Result<Value, ApiError> {
    let row = load_plan(tx, plan).await?;
    let plan_driver: Uuid = row.try_get("driver_user_id").map_err(ApiError::internal)?;
    if Some(plan_driver) != driver {
        return Ok(json!({"route":null,"assessment":null,"assigned_driver_user_id":driver}));
    }
    let completed = sqlx::query(
        "select a.assessment_sha256::text, a.checkpoint_count
           from public.contract_milestones m join public.gps_route_assessments a
             on a.assessment_sha256=m.evidence_sig_hash
          where m.lot_id=$1 and m.milestone_code='GPS_TRANSIT_VERIFIED'
            and m.status='COMPLETED' and a.route_plan_id=$2",
    )
    .bind(lot)
    .bind(plan)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    let assessment = if let Some(completed) = completed {
        json!({
            "status":"VERIFIED",
            "assessment_sha256":completed.try_get::<String,_>("assessment_sha256").map_err(ApiError::internal)?,
            "checkpoint_count":completed.try_get::<i32,_>("checkpoint_count").map_err(ApiError::internal)?,
        })
    } else {
        Value::Null
    };
    Ok(json!({"route":plan_json(&row)?, "assessment":assessment,"assigned_driver_user_id":driver}))
}

async fn get_route(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::Driver],
    )?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let (driver, plan) = lock_lot(&mut tx, lot_id, &auth, actor, false).await?;
    let result = match plan {
        Some(plan) => route_json(&mut tx, lot_id, plan, driver).await?,
        None => json!({"route":null,"assessment":null,"assigned_driver_user_id":driver}),
    };
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(result))
}

async fn plan_route(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<PlanRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    if !(150..=2000).contains(&request.corridor_m) || !(30..=300).contains(&request.max_gap_seconds)
    {
        return Err(ApiError::unprocessable("INVALID_GPS_ROUTE_LIMITS"));
    }
    if PathGeometry::new(&request.coordinates, request.corridor_m).is_none() {
        return Err(ApiError::unprocessable("INVALID_GPS_ROUTE_COORDINATES"));
    }
    let starts = parse_utc(&request.starts_at_utc)?;
    let ends = parse_utc(&request.ends_at_utc)?;
    if ends <= starts || ends - starts > Duration::hours(72) {
        return Err(ApiError::unprocessable("INVALID_GPS_ROUTE_WINDOW"));
    }
    let payload = json!({
        "action":"PLAN_GPS_ROUTE_V1",
        "lot_id":lot_id,
        "driver_user_id":request.driver_user_id,
        "coordinates":request.coordinates,
        "starts_at_utc":request.starts_at_utc,
        "ends_at_utc":request.ends_at_utc,
        "corridor_m":request.corridor_m,
        "max_gap_seconds":request.max_gap_seconds,
    });
    let plan_sha = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    let pool = pool(&state)?;
    postgres::verify_actor_signature(pool, &auth, &payload, &request.route_sig).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let (driver, old_plan) = lock_lot(&mut tx, lot_id, &auth, actor, true).await?;
    if driver != Some(request.driver_user_id) {
        return Err(ApiError::conflict("GPS_ROUTE_DRIVER_CHANGED"));
    }
    if let Some(old_plan) = old_plan {
        let row = load_plan(&mut tx, old_plan).await?;
        if row
            .try_get::<String, _>("plan_sha256")
            .map_err(ApiError::internal)?
            == plan_sha
        {
            let result = route_json(&mut tx, lot_id, old_plan, driver).await?;
            tx.commit().await.map_err(ApiError::internal)?;
            return Ok(Json(result));
        }
    }
    let now: DateTime<Utc> = sqlx::query_scalar("select clock_timestamp()")
        .fetch_one(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    if starts <= now || starts > now + Duration::days(14) {
        return Err(ApiError::unprocessable("INVALID_GPS_ROUTE_WINDOW"));
    }
    let plan = Uuid::new_v4();
    sqlx::query(
        "insert into public.gps_route_plans
            (id,lot_id,driver_user_id,operator_user_id,coordinates,starts_at_utc,ends_at_utc,
             corridor_m,max_gap_seconds,plan_sha256,signed_payload,route_sig,created_at)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
    )
    .bind(plan)
    .bind(lot_id)
    .bind(request.driver_user_id)
    .bind(actor)
    .bind(&payload["coordinates"])
    .bind(starts)
    .bind(ends)
    .bind(request.corridor_m)
    .bind(request.max_gap_seconds)
    .bind(&plan_sha)
    .bind(&payload)
    .bind(&request.route_sig)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    sqlx::query("update public.lots set gps_route_plan_id=$2 where id=$1")
        .bind(lot_id)
        .bind(plan)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    reset_completed(&mut tx, lot_id).await?;
    postgres::append_audit(
        &mut tx,
        actor,
        auth.role,
        "GPS_ROUTE_PLANNED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &plan_sha,
        true,
    )
    .await?;
    let result = route_json(&mut tx, lot_id, plan, driver).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(result))
}

pub(crate) async fn reset_completed(
    tx: &mut Transaction<'_, Postgres>,
    lot: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "update public.contract_milestones
                 set status='PENDING', completed_at_utc=null, evidence_sig_hash=null
                 where lot_id=$1 and milestone_code in ('GPS_TRANSIT_VERIFIED','EXPORT_GATE_CLEARED') and status='COMPLETED'",
    )
    .bind(lot)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

pub(crate) async fn invalidate_if_late(
    tx: &mut Transaction<'_, Postgres>,
    lot: Uuid,
    driver: Uuid,
    recorded_at: DateTime<Utc>,
) -> Result<(), ApiError> {
    sqlx::query(
        "update public.contract_milestones m
                 set status='PENDING', completed_at_utc=null, evidence_sig_hash=null
                 from public.lots l join public.gps_route_plans p on p.id=l.gps_route_plan_id
                 where m.lot_id=l.id and l.id=$1 and l.driver_user_id=$2 and p.driver_user_id=$2
                   and $3 between p.starts_at_utc and p.ends_at_utc
                   and m.milestone_code='GPS_TRANSIT_VERIFIED' and m.status='COMPLETED'",
    )
    .bind(lot)
    .bind(driver)
    .bind(recorded_at)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

async fn assess_route(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let (driver, plan_id) = lock_lot(&mut tx, lot_id, &auth, actor, true).await?;
    let plan_id = plan_id.ok_or_else(|| ApiError::conflict("GPS_ROUTE_NOT_PLANNED"))?;
    let plan = load_plan(&mut tx, plan_id).await?;
    let plan_driver: Uuid = plan.try_get("driver_user_id").map_err(ApiError::internal)?;
    if driver != Some(plan_driver) {
        return Err(ApiError::conflict("GPS_ROUTE_DRIVER_CHANGED"));
    }
    let starts: DateTime<Utc> = plan.try_get("starts_at_utc").map_err(ApiError::internal)?;
    let ends: DateTime<Utc> = plan.try_get("ends_at_utc").map_err(ApiError::internal)?;
    let created_at: DateTime<Utc> = plan.try_get("created_at").map_err(ApiError::internal)?;
    let now: DateTime<Utc> = sqlx::query_scalar("select clock_timestamp()")
        .fetch_one(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    if now < ends {
        return Err(ApiError::conflict("GPS_ROUTE_WINDOW_STILL_OPEN"));
    }
    let coordinates: Vec<[f64; 2]> =
        serde_json::from_value(plan.try_get("coordinates").map_err(ApiError::internal)?)
            .map_err(ApiError::internal)?;
    let corridor: i32 = plan.try_get("corridor_m").map_err(ApiError::internal)?;
    let gap: i32 = plan
        .try_get("max_gap_seconds")
        .map_err(ApiError::internal)?;
    let geometry = PathGeometry::new(&coordinates, corridor)
        .ok_or_else(|| ApiError::internal("invalid persisted GPS plan"))?;

    let rows = sqlx::query_as::<_, (f64, f64, f64, DateTime<Utc>, String)>(
        "select lon,lat,accuracy_m,recorded_at_utc,payload_sha256
         from public.gps_checkpoints
         where lot_id=$1 and driver_user_id=$2 and recorded_at_utc between $3 and $4
           and payload_sha256 is not null and synced_at_utc >= greatest($5, recorded_at_utc)
         order by recorded_at_utc,id limit $6",
    )
    .bind(lot_id)
    .bind(plan_driver)
    .bind(starts)
    .bind(ends)
    .bind(created_at)
    .bind((MAX_POINTS + 1) as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let checkpoint_count = rows.len();
    let (reasons, hashes) = tokio::task::spawn_blocking(move || {
        if rows.len() > MAX_POINTS {
            return (vec!["CHECKPOINT_LIMIT_EXCEEDED"], Vec::new());
        }
        let mut points = Vec::with_capacity(rows.len());
        let mut hashes = Vec::with_capacity(rows.len());
        for (lon, lat, accuracy_m, time, hash) in rows {
            points.push(Checkpoint {
                location: Point::from_degrees([lon, lat]),
                accuracy_m,
                time,
            });
            hashes.push(hash);
        }
        (evaluate(&geometry, &points, corridor, gap), hashes)
    })
    .await
    .map_err(ApiError::internal)?;
    if !reasons.is_empty() {
        tx.commit().await.map_err(ApiError::internal)?;
        return Ok(Json(json!({
            "status":"INSUFFICIENT_EVIDENCE",
            "reasons":reasons,
            "checkpoint_count":checkpoint_count,
        })));
    }
    let plan_sha: String = plan.try_get("plan_sha256").map_err(ApiError::internal)?;
    let assessment = json!({
        "action":"ASSESS_GPS_ROUTE_V1",
        "lot_id":lot_id,
        "route_plan_id":plan_id,
        "plan_sha256":plan_sha,
        "ordered_checkpoint_sha256":hashes,
    });
    let digest = sha256_hex(&canonicalize(&assessment).map_err(ApiError::internal)?);
    let milestone = sqlx::query_scalar::<_, Uuid>(
        "select m.id from public.contract_milestones m
         join public.lot_contracts c on c.id=m.contract_id and c.lot_id=m.lot_id
         where m.lot_id=$1 and c.status='ACTIVE' and m.milestone_code='GPS_TRANSIT_VERIFIED'
           and (m.assigned_user_id is null or m.assigned_user_id=$2)
           and m.status <> 'DISPUTED' for update of c,m",
    )
    .bind(lot_id)
    .bind(plan_driver)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::conflict("GPS_TRANSIT_MILESTONE_UNAVAILABLE"))?;
    let inserted = sqlx::query(
        "insert into public.gps_route_assessments(route_plan_id,assessed_by,checkpoint_count,assessment_sha256)
         values($1,$2,$3,$4) on conflict (assessment_sha256) do nothing",
    )
    .bind(plan_id).bind(actor).bind(checkpoint_count as i32).bind(&digest)
    .execute(&mut *tx).await.map_err(ApiError::internal)?;
    sqlx::query(
        "update public.contract_milestones set status='COMPLETED', evidence_sig_hash=$2,
           assigned_user_id=$3,completed_at_utc=now()
         where id=$1 and (status <> 'COMPLETED' or evidence_sig_hash is distinct from cast($2 as char(64)))",
    )
    .bind(milestone).bind(&digest).bind(plan_driver).execute(&mut *tx).await.map_err(ApiError::internal)?;
    if inserted.rows_affected() > 0 {
        postgres::append_audit(
            &mut tx,
            actor,
            auth.role,
            "GPS_ROUTE_ASSESSED",
            Some(lot_id),
            None,
            "WEB_PORTAL",
            &digest,
            true,
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(json!({
        "status":"VERIFIED",
        "reasons":[],
        "checkpoint_count":checkpoint_count,
        "assessment_sha256":digest,
    })))
}

#[derive(Clone, Copy)]
struct Point([f64; 3]);
impl Point {
    fn from_degrees([lon, lat]: [f64; 2]) -> Self {
        let (sin_lat, cos_lat) = lat.to_radians().sin_cos();
        let (sin_lon, cos_lon) = lon.to_radians().sin_cos();
        Self([cos_lat * cos_lon, cos_lat * sin_lon, sin_lat])
    }
    fn dot(self, other: Self) -> f64 {
        self.0.iter().zip(other.0).map(|(a, b)| a * b).sum()
    }
    fn angle(self, other: Self) -> f64 {
        let cross = [
            self.0[1] * other.0[2] - self.0[2] * other.0[1],
            self.0[2] * other.0[0] - self.0[0] * other.0[2],
            self.0[0] * other.0[1] - self.0[1] * other.0[0],
        ];
        cross
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .sqrt()
            .atan2(self.dot(other))
    }
    fn distance(self, other: Self) -> f64 {
        self.angle(other) * EARTH_RADIUS_M
    }
}

struct Segment {
    a: Point,
    b: Point,
    tangent: Point,
    angle: f64,
    start_distance_m: f64,
}

struct PathGeometry {
    start: Point,
    end: Point,
    segments: Vec<Segment>,
}

impl PathGeometry {
    fn new(coordinates: &[[f64; 2]], corridor_m: i32) -> Option<Self> {
        if !(2..=128).contains(&coordinates.len())
            || coordinates
                .iter()
                .any(|[lon, lat]| !(-180.0..=180.0).contains(lon) || !(-90.0..=90.0).contains(lat))
        {
            return None;
        }
        let points: Vec<_> = coordinates
            .iter()
            .copied()
            .map(Point::from_degrees)
            .collect();
        let start = points[0];
        let end = *points.last()?;
        if start.distance(end) < (f64::from(corridor_m) * 2.0).max(500.0) {
            return None;
        }
        let mut segments = Vec::with_capacity(points.len() - 1);
        let mut distance = 0.0;
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let angle = a.angle(b);
            let length = angle * EARTH_RADIUS_M;
            if !(1.0..=250_000.0).contains(&length) {
                return None;
            }
            let (sin, cos) = angle.sin_cos();
            let tangent = Point(std::array::from_fn(|i| (b.0[i] - a.0[i] * cos) / sin));
            segments.push(Segment {
                a,
                b,
                tangent,
                angle,
                start_distance_m: distance,
            });
            distance += length;
        }
        (distance <= 5_000_000.0).then_some(Self {
            start,
            end,
            segments,
        })
    }

    fn project(&self, point: Point) -> (f64, f64) {
        let mut best = (f64::NEG_INFINITY, 0.0);
        for segment in &self.segments {
            let a = point.dot(segment.a);
            let t = point.dot(segment.tangent);
            let along = t.atan2(a);
            let (dot, offset) = if (0.0..=segment.angle).contains(&along) {
                (a.hypot(t), along)
            } else {
                let b = point.dot(segment.b);
                if a >= b { (a, 0.0) } else { (b, segment.angle) }
            };
            if dot > best.0 {
                best = (dot, segment.start_distance_m + offset * EARTH_RADIUS_M);
            }
        }
        (best.0.clamp(-1.0, 1.0).acos() * EARTH_RADIUS_M, best.1)
    }
}

struct Checkpoint {
    location: Point,
    accuracy_m: f64,
    time: DateTime<Utc>,
}

fn evaluate(
    route: &PathGeometry,
    points: &[Checkpoint],
    corridor_m: i32,
    max_gap_seconds: i32,
) -> Vec<&'static str> {
    if points.len() < 3 {
        return vec!["NOT_ENOUGH_CHECKPOINTS"];
    }
    let corridor = f64::from(corridor_m);
    let first = &points[0];
    let last = &points[points.len() - 1];
    let endpoint_radius = corridor.min(500.0);
    let mut reasons = Vec::new();
    if first.location.distance(route.start) + first.accuracy_m > endpoint_radius {
        reasons.push("START_NOT_OBSERVED");
    }
    if last.location.distance(route.end) + last.accuracy_m > endpoint_radius {
        reasons.push("DESTINATION_NOT_OBSERVED");
    }
    let (mut poor, mut outside, mut gap, mut ambiguous, mut progression) =
        (false, false, false, false, false);
    let mut previous: Option<(&Checkpoint, f64)> = None;
    let mut max_progress = 0.0_f64;
    for point in points {
        let accuracy = point.accuracy_m;
        poor |= !(0.0..=MAX_ACCURACY_M).contains(&accuracy);
        let (cross_track, along) = route.project(point.location);
        outside |= cross_track + accuracy > corridor;
        if let Some((last, previous_along)) = previous {
            let elapsed_ms = (point.time - last.time).num_milliseconds();
            ambiguous |= elapsed_ms <= 0;
            gap |= elapsed_ms > i64::from(max_gap_seconds) * 1000;
            let max_displacement =
                elapsed_ms as f64 / 1000.0 * MAX_SPEED_M_PER_S + accuracy + last.accuracy_m + 50.0;
            progression |= along - previous_along > max_displacement
                || point.location.distance(last.location) > max_displacement
                || max_progress - along > 2.0 * corridor;
        }
        max_progress = max_progress.max(along);
        previous = Some((point, along));
    }
    for (failed, reason) in [
        (poor, "ACCURACY_TOO_LOW"),
        (outside, "OUTSIDE_PLANNED_CORRIDOR"),
        (gap, "TIME_GAP_TOO_LARGE"),
        (ambiguous, "AMBIGUOUS_TIMESTAMPS"),
        (progression, "ROUTE_PROGRESS_IMPLAUSIBLE"),
    ] {
        if failed {
            reasons.push(reason);
        }
    }
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(lon: f64, lat: f64, seconds: i64) -> Checkpoint {
        Checkpoint {
            location: Point::from_degrees([lon, lat]),
            accuracy_m: 10.0,
            time: DateTime::from_timestamp(1_700_000_000 + seconds, 0).unwrap(),
        }
    }

    #[test]
    fn route_requires_ordered_coverage_within_corridor_and_gap() {
        let plan = PathGeometry::new(&[[104.0, 43.0], [104.018, 43.0]], 150).unwrap();
        let mut points = [
            point(104.0, 43.0, 0),
            point(104.009, 43.0, 30),
            point(104.018, 43.0, 60),
        ];
        assert!(evaluate(&plan, &points, 150, 30).is_empty());
        assert_eq!(
            evaluate(&plan, &points[..2], 150, 30),
            ["NOT_ENOUGH_CHECKPOINTS"]
        );
        points[1] = point(104.009, 43.01, 35);
        let failed = evaluate(&plan, &points, 150, 30);
        assert!(failed.contains(&"OUTSIDE_PLANNED_CORRIDOR"));
        assert!(failed.contains(&"TIME_GAP_TOO_LARGE"));
        points[1] = point(104.009, 43.0, 0);
        let failed = evaluate(&plan, &points, 150, 60);
        assert!(failed.contains(&"AMBIGUOUS_TIMESTAMPS"));
        assert!(failed.contains(&"ROUTE_PROGRESS_IMPLAUSIBLE"));
        points[1] = point(104.009, 43.0, 30);
        points[1].accuracy_m = 175.0;
        assert!(evaluate(&plan, &points, 150, 60).contains(&"ACCURACY_TOO_LOW"));
        points[0] = point(104.003, 43.0, 0);
        assert!(evaluate(&plan, &points, 150, 60).contains(&"START_NOT_OBSERVED"));
    }

    #[test]
    fn spherical_projection_handles_antimeridian_and_rejects_degenerate_path() {
        assert!(PathGeometry::new(&[[104.0, 43.0], [104.0, 43.0]], 150).is_none());
        assert!(PathGeometry::new(&[[104.0, 43.0], [f64::NAN, 43.0]], 150).is_none());
        let plan = PathGeometry::new(&[[179.99, 43.0], [-179.99, 43.0]], 150).unwrap();
        let points = [
            point(179.99, 43.0, 0),
            point(180.0, 43.0, 25),
            point(-179.99, 43.0, 50),
        ];
        assert!(evaluate(&plan, &points, 150, 30).is_empty());
        let (cross, along) = plan.project(Point::from_degrees([0.0, 43.0]));
        assert!(cross > 1_000_000.0);
        assert!(along >= 0.0);
    }
}
