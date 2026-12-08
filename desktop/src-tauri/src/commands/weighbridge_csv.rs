use crate::commands::sqlite_outbox::DbState;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::fs;
use std::path::Path;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeighbridgePreset {
    pub name: String,
    pub mapping: ColumnMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ColumnMapping {
    pub lot_code: Option<String>,
    pub truck_plate: Option<String>,
    pub gross_wmt: Option<String>,
    pub tare_wmt: Option<String>,
    pub net_wmt: Option<String>,
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeighbridgeRow {
    pub row_number: usize,
    pub lot_code: String,
    pub truck_plate: String,
    pub gross_wmt: Option<f64>,
    pub tare_wmt: Option<f64>,
    pub net_wmt: Option<f64>,
    pub timestamp: String,
    pub errors: Vec<String>,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseResult {
    pub rows: Vec<WeighbridgeRow>,
    pub total_rows: usize,
    pub valid_rows: usize,
    pub invalid_rows: usize,
}

#[tauri::command]
pub async fn parse_weighbridge_csv(
    path: String,
    mapping: Option<ColumnMapping>,
) -> Result<ParseResult, String> {
    let mapping = mapping.unwrap_or_default();
    let content = fs::read_to_string(&path).map_err(|e| format!("read csv: {e}"))?;
    parse_csv_content(&content, &mapping)
}

pub fn parse_csv_content(content: &str, mapping: &ColumnMapping) -> Result<ParseResult, String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|e| format!("csv headers: {e}"))?
        .clone();

    let mut rows = Vec::new();
    for (i, result) in rdr.records().enumerate() {
        let record = match result {
            Ok(r) => r,
            Err(e) => {
                rows.push(WeighbridgeRow {
                    row_number: i + 2,
                    lot_code: String::new(),
                    truck_plate: String::new(),
                    gross_wmt: None,
                    tare_wmt: None,
                    net_wmt: None,
                    timestamp: String::new(),
                    errors: vec![format!("CSV parse error: {e}")],
                    raw: serde_json::Value::Null,
                });
                continue;
            }
        };

        let mut raw_obj = serde_json::Map::new();
        for (h, v) in headers.iter().zip(record.iter()) {
            raw_obj.insert(h.to_string(), serde_json::Value::String(v.to_string()));
        }

        let lot_code = get_mapped(&headers, &record, mapping.lot_code.as_deref(), &["lot_code", "lot", "code", "лот"]);
        let truck_plate = get_mapped(&headers, &record, mapping.truck_plate.as_deref(), &["truck_plate", "plate", "truck", "машин"]);
        let gross_wmt = get_mapped_f64(&headers, &record, mapping.gross_wmt.as_deref(), &["gross_wmt", "gross", "бохир"]);
        let tare_wmt = get_mapped_f64(&headers, &record, mapping.tare_wmt.as_deref(), &["tare_wmt", "tare", "цэвэр"]);
        let net_wmt = get_mapped_f64(&headers, &record, mapping.net_wmt.as_deref(), &["net_wmt", "net", "цэвэр_жин"]);
        let timestamp = get_mapped(&headers, &record, mapping.timestamp.as_deref(), &["timestamp", "time", "date", "огноо"]);

        let mut errors = Vec::new();
        if lot_code.trim().is_empty() {
            errors.push("lot_code is required".to_string());
        }
        let net = net_wmt.or_else(|| match (gross_wmt, tare_wmt) {
            (Some(g), Some(t)) => Some(g - t),
            _ => None,
        });
        if net.is_none() {
            errors.push("net_wmt or gross/tare required".to_string());
        }
        if let Some(n) = net {
            if n < 0.0 {
                errors.push("net_wmt must be >= 0".to_string());
            }
        }

        rows.push(WeighbridgeRow {
            row_number: i + 2,
            lot_code,
            truck_plate,
            gross_wmt,
            tare_wmt,
            net_wmt: net,
            timestamp,
            errors,
            raw: serde_json::Value::Object(raw_obj),
        });
    }

    let total_rows = rows.len();
    let invalid_rows = rows.iter().filter(|r| !r.errors.is_empty()).count();
    let valid_rows = total_rows.saturating_sub(invalid_rows);

    Ok(ParseResult {
        rows,
        total_rows,
        valid_rows,
        invalid_rows,
    })
}

fn get_mapped(headers: &csv::StringRecord, record: &csv::StringRecord, explicit: Option<&str>, fallbacks: &[&str]) -> String {
    let keys: Vec<&str> = explicit.into_iter().chain(fallbacks.iter().copied()).collect();
    for key in keys {
        if let Some(idx) = headers.iter().position(|h| h.eq_ignore_ascii_case(key)) {
            if let Some(v) = record.get(idx) {
                let v = v.trim();
                if !v.is_empty() {
                    return v.to_string();
                }
            }
        }
    }
    String::new()
}

fn get_mapped_f64(headers: &csv::StringRecord, record: &csv::StringRecord, explicit: Option<&str>, fallbacks: &[&str]) -> Option<f64> {
    let raw = get_mapped(headers, record, explicit, fallbacks);
    if raw.is_empty() {
        return None;
    }
    raw.replace(',', "").parse::<f64>().ok()
}

#[tauri::command]
pub async fn save_weighbridge_preset(
    db: State<'_, DbState>,
    name: String,
    mapping: ColumnMapping,
) -> Result<(), String> {
    let mapping_json = serde_json::to_string(&mapping).map_err(|e| format!("serialize mapping: {e}"))?;
    let mut tx = db.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    sqlx::query(
        "INSERT INTO weighbridge_presets (name, mapping_json) VALUES (?1, ?2)
         ON CONFLICT(name) DO UPDATE SET mapping_json = excluded.mapping_json",
    )
    .bind(&name)
    .bind(&mapping_json)
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("save preset: {e}"))?;
    tx.commit().await.map_err(|e| format!("commit: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn list_weighbridge_presets(db: State<'_, DbState>) -> Result<Vec<WeighbridgePreset>, String> {
    let rows = sqlx::query("SELECT name, mapping_json FROM weighbridge_presets ORDER BY name ASC")
        .fetch_all(&db.pool)
        .await
        .map_err(|e| format!("list presets: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        let name: String = row.get("name");
        let mapping_json: String = row.get("mapping_json");
        let mapping: ColumnMapping = serde_json::from_str(&mapping_json)
            .map_err(|e| format!("parse preset {name}: {e}"))?;
        out.push(WeighbridgePreset { name, mapping });
    }
    Ok(out)
}

#[tauri::command]
pub async fn export_error_csv(path: String, rows: Vec<WeighbridgeRow>) -> Result<String, String> {
    let out_path = Path::new(&path);
    let mut wtr = csv::Writer::from_path(out_path).map_err(|e| format!("create csv: {e}"))?;
    wtr.write_record(["row_number", "lot_code", "truck_plate", "net_wmt", "timestamp", "errors"])
        .map_err(|e| format!("write header: {e}"))?;
    for row in rows.iter().filter(|r| !r.errors.is_empty()) {
        wtr.write_record([
            row.row_number.to_string(),
            row.lot_code.clone(),
            row.truck_plate.clone(),
            row.net_wmt.map(|v| v.to_string()).unwrap_or_default(),
            row.timestamp.clone(),
            row.errors.join("; "),
        ])
        .map_err(|e| format!("write row: {e}"))?;
    }
    wtr.flush().map_err(|e| format!("flush csv: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}
