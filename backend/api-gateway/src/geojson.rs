use serde_json::Value;

const EPSILON: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

/// Validates the concession subset used by MineraProof: RFC 7946 Polygon or
/// MultiPolygon geometry, optionally wrapped in a Feature or FeatureCollection.
/// Exterior rings must be counter-clockwise and holes clockwise. Invalid or
/// self-intersecting rings are rejected instead of being silently repaired,
/// because the exact geometry is part of the signed passport payload.
pub(crate) fn validate_concession(value: &Value) -> Result<(), &'static str> {
    let object = value.as_object().ok_or("GEOJSON_NOT_OBJECT")?;
    match object.get("type").and_then(Value::as_str) {
        Some("Polygon") | Some("MultiPolygon") => validate_geometry(value),
        Some("Feature") => {
            let geometry = object.get("geometry").ok_or("GEOJSON_GEOMETRY_MISSING")?;
            validate_geometry(geometry)
        }
        Some("FeatureCollection") => {
            let features = object
                .get("features")
                .and_then(Value::as_array)
                .ok_or("GEOJSON_FEATURES_INVALID")?;
            if features.len() != 1 {
                return Err("CONCESSION_REQUIRES_ONE_FEATURE");
            }
            let feature = features[0]
                .as_object()
                .filter(|feature| feature.get("type").and_then(Value::as_str) == Some("Feature"))
                .ok_or("GEOJSON_FEATURE_INVALID")?;
            validate_geometry(feature.get("geometry").ok_or("GEOJSON_GEOMETRY_MISSING")?)
        }
        _ => Err("CONCESSION_GEOMETRY_TYPE_INVALID"),
    }
}

fn validate_geometry(value: &Value) -> Result<(), &'static str> {
    let object = value.as_object().ok_or("GEOJSON_GEOMETRY_INVALID")?;
    let coordinates = object
        .get("coordinates")
        .and_then(Value::as_array)
        .ok_or("GEOJSON_COORDINATES_INVALID")?;
    match object.get("type").and_then(Value::as_str) {
        Some("Polygon") => validate_polygon(coordinates),
        Some("MultiPolygon") => {
            if coordinates.is_empty() {
                return Err("GEOJSON_EMPTY_MULTIPOLYGON");
            }
            for polygon in coordinates {
                validate_polygon(
                    polygon
                        .as_array()
                        .ok_or("GEOJSON_POLYGON_COORDINATES_INVALID")?,
                )?;
            }
            Ok(())
        }
        _ => Err("CONCESSION_GEOMETRY_TYPE_INVALID"),
    }
}

fn validate_polygon(rings: &[Value]) -> Result<(), &'static str> {
    if rings.is_empty() {
        return Err("GEOJSON_EMPTY_POLYGON");
    }
    for (index, ring_value) in rings.iter().enumerate() {
        let positions = ring_value.as_array().ok_or("GEOJSON_RING_INVALID")?;
        let ring = positions
            .iter()
            .map(parse_position)
            .collect::<Result<Vec<_>, _>>()?;
        validate_ring(&ring, index == 0)?;
    }
    Ok(())
}

fn parse_position(value: &Value) -> Result<Point, &'static str> {
    let position = value.as_array().ok_or("GEOJSON_POSITION_INVALID")?;
    if position.len() != 2 {
        return Err("GEOJSON_POSITION_MUST_BE_2D");
    }
    let x = position[0].as_f64().ok_or("GEOJSON_LONGITUDE_INVALID")?;
    let y = position[1].as_f64().ok_or("GEOJSON_LATITUDE_INVALID")?;
    if !x.is_finite()
        || !y.is_finite()
        || !(-180.0..=180.0).contains(&x)
        || !(-90.0..=90.0).contains(&y)
    {
        return Err("GEOJSON_POSITION_OUT_OF_RANGE");
    }
    Ok(Point { x, y })
}

fn validate_ring(ring: &[Point], exterior: bool) -> Result<(), &'static str> {
    if ring.len() < 4 {
        return Err("GEOJSON_RING_TOO_SHORT");
    }
    if ring.first() != ring.last() {
        return Err("GEOJSON_RING_NOT_CLOSED");
    }
    if ring.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("GEOJSON_DUPLICATE_VERTEX");
    }
    let area = signed_area(ring);
    if area.abs() <= EPSILON {
        return Err("GEOJSON_RING_ZERO_AREA");
    }
    if exterior && area < 0.0 {
        return Err("GEOJSON_EXTERIOR_NOT_CCW");
    }
    if !exterior && area > 0.0 {
        return Err("GEOJSON_HOLE_NOT_CW");
    }
    if self_intersects(ring) {
        return Err("GEOJSON_RING_SELF_INTERSECTS");
    }
    Ok(())
}

fn signed_area(ring: &[Point]) -> f64 {
    ring.windows(2)
        .map(|edge| edge[0].x * edge[1].y - edge[1].x * edge[0].y)
        .sum::<f64>()
        / 2.0
}

fn self_intersects(ring: &[Point]) -> bool {
    let edge_count = ring.len() - 1;
    for first in 0..edge_count {
        for second in first + 1..edge_count {
            if second == first + 1 || (first == 0 && second == edge_count - 1) {
                continue;
            }
            if segments_intersect(ring[first], ring[first + 1], ring[second], ring[second + 1]) {
                return true;
            }
        }
    }
    false
}

fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    let o1 = orientation(a, b, c);
    let o2 = orientation(a, b, d);
    let o3 = orientation(c, d, a);
    let o4 = orientation(c, d, b);
    if o1 * o2 < -EPSILON && o3 * o4 < -EPSILON {
        return true;
    }
    (o1.abs() <= EPSILON && on_segment(a, b, c))
        || (o2.abs() <= EPSILON && on_segment(a, b, d))
        || (o3.abs() <= EPSILON && on_segment(c, d, a))
        || (o4.abs() <= EPSILON && on_segment(c, d, b))
}

fn orientation(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn on_segment(a: Point, b: Point, p: Point) -> bool {
    p.x >= a.x.min(b.x) - EPSILON
        && p.x <= a.x.max(b.x) + EPSILON
        && p.y >= a.y.min(b.y) - EPSILON
        && p.y <= a.y.max(b.y) + EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_ccw_polygon_and_feature_collection() {
        let geometry = json!({"type":"Polygon","coordinates":[[[104.1,42.9],[104.5,42.9],[104.5,43.2],[104.1,43.2],[104.1,42.9]]]});
        assert_eq!(validate_concession(&geometry), Ok(()));
        let collection = json!({"type":"FeatureCollection","features":[{"type":"Feature","properties":{},"geometry":geometry}]});
        assert_eq!(validate_concession(&collection), Ok(()));
    }

    #[test]
    fn rejects_open_clockwise_and_self_intersecting_rings() {
        let open = json!({"type":"Polygon","coordinates":[[[104.0,43.0],[105.0,43.0],[105.0,44.0],[104.0,44.0]]]});
        assert_eq!(validate_concession(&open), Err("GEOJSON_RING_NOT_CLOSED"));
        let clockwise = json!({"type":"Polygon","coordinates":[[[104.0,43.0],[104.0,44.0],[105.0,44.0],[105.0,43.0],[104.0,43.0]]]});
        assert_eq!(
            validate_concession(&clockwise),
            Err("GEOJSON_EXTERIOR_NOT_CCW")
        );
        let bow_tie = json!({"type":"Polygon","coordinates":[[[104.0,43.0],[105.0,44.0],[104.0,44.0],[105.0,43.0],[104.0,43.0]]]});
        assert!(matches!(
            validate_concession(&bow_tie),
            Err("GEOJSON_RING_ZERO_AREA") | Err("GEOJSON_RING_SELF_INTERSECTS")
        ));
    }

    #[test]
    fn rejects_non_polygon_and_out_of_range_positions() {
        assert_eq!(
            validate_concession(&json!({"type":"Point","coordinates":[104,43]})),
            Err("CONCESSION_GEOMETRY_TYPE_INVALID")
        );
        let invalid = json!({"type":"Polygon","coordinates":[[[181.0,43.0],[182.0,43.0],[182.0,44.0],[181.0,43.0]]]});
        assert_eq!(
            validate_concession(&invalid),
            Err("GEOJSON_POSITION_OUT_OF_RANGE")
        );
    }
}
