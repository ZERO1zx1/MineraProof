use serde::Serialize;
use std::io::Read;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortInfo {
    pub port_name: String,
    pub port_type: String,
}

/// List available serial / COM ports (RS-232 / USB-to-Serial weighbridge).
#[tauri::command]
pub async fn serial_list_ports() -> Result<Vec<SerialPortInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let ports = serialport::available_ports().map_err(|e| format!("list ports: {e}"))?;
        Ok(ports
            .into_iter()
            .map(|p| SerialPortInfo {
                port_name: p.port_name,
                port_type: format!("{:?}", p.port_type),
            })
            .collect())
    })
    .await
    .map_err(|e| format!("serial task join: {e}"))?
}

/// Read a weight value from a serial port. Returns raw line and best-effort parsed number.
#[tauri::command]
pub async fn serial_read_weight(
    port_name: String,
    baud_rate: u32,
    timeout_ms: Option<u64>,
) -> Result<serde_json::Value, String> {
    let timeout = Duration::from_millis(timeout_ms.unwrap_or(2000));
    tauri::async_runtime::spawn_blocking(move || {
        let mut port = serialport::new(&port_name, baud_rate)
            .timeout(timeout)
            .open()
            .map_err(|e| format!("open port {port_name}: {e}"))?;

        let mut buf = [0u8; 1024];
        let n = port.read(&mut buf).map_err(|e| format!("read port: {e}"))?;
        let raw = String::from_utf8_lossy(&buf[..n]).to_string();
        let parsed = raw
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .find(|t| !t.is_empty() && *t != "-" && *t != ".")
            .and_then(|t| t.parse::<f64>().ok());

        Ok(serde_json::json!({
            "portName": port_name,
            "baudRate": baud_rate,
            "raw": raw,
            "weight": parsed,
        }))
    })
    .await
    .map_err(|e| format!("serial task join: {e}"))?
}
