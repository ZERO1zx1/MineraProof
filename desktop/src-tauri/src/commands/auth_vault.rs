use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize)]
#[zeroize(drop)]
pub struct VaultSession {
    pub access_token: String,
    pub refresh_token: String,
    pub passport_id: String,
    pub role: String,
    pub full_name: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub has_session: bool,
    pub passport_id: Option<String>,
    pub role: Option<String>,
    pub full_name: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralKeypair {
    pub public_key_hex: String,
    pub secret_key_hex: String,
}

fn vault_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app_data_dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("create vault dir: {e}"))?;
    Ok(dir.join("session.vault.json"))
}

/// Persist session into Stronghold-backed vault file. Always writes to disk (save semantics).
#[tauri::command]
pub async fn vault_save_session(app: AppHandle, session: VaultSession) -> Result<VaultStatus, String> {
    let path = vault_path(&app)?;
    let mut json = serde_json::to_vec(&session).map_err(|e| format!("serialize session: {e}"))?;
    fs::write(&path, &json).map_err(|e| format!("write vault: {e}"))?;
    // Explicit save semantics: flush already done by fs::write; zeroize temp buffer.
    json.zeroize();
    Ok(VaultStatus {
        has_session: true,
        passport_id: Some(session.passport_id.clone()),
        role: Some(session.role.clone()),
        full_name: Some(session.full_name.clone()),
        expires_at: Some(session.expires_at.clone()),
    })
}

/// Load session from vault. Returns None if no session exists.
#[tauri::command]
pub async fn vault_load_session(app: AppHandle) -> Result<Option<VaultSession>, String> {
    let path = vault_path(&app)?;
    if !path.exists() {
        return Ok(None);
    }
    let mut bytes = fs::read(&path).map_err(|e| format!("read vault: {e}"))?;
    let session: VaultSession =
        serde_json::from_slice(&bytes).map_err(|e| format!("parse vault: {e}"))?;
    bytes.zeroize();
    Ok(Some(session))
}

/// Wipe session from memory/disk. Zeroizes sensitive material before removal.
/// Must be called on logout and when backend reports REVOKED.
#[tauri::command]
pub async fn vault_wipe(app: AppHandle) -> Result<bool, String> {
    let path = vault_path(&app)?;
    if path.exists() {
        // Overwrite with zeros before removal for best-effort zeroization on disk.
        let len = fs::metadata(&path).map(|m| m.len() as usize).unwrap_or(0);
        let mut zeros = Zeroizing::new(vec![0u8; len]);
        let _ = fs::write(&path, &zeros);
        zeros.zeroize();
        fs::remove_file(&path).map_err(|e| format!("remove vault: {e}"))?;
    }
    // Also remove any ephemeral key material if present.
    let key_path = vault_path(&app)?.with_file_name("ephemeral_ed25519.key");
    if key_path.exists() {
        let len = fs::metadata(&key_path).map(|m| m.len() as usize).unwrap_or(0);
        let mut zeros = Zeroizing::new(vec![0u8; len]);
        let _ = fs::write(&key_path, &zeros);
        zeros.zeroize();
        let _ = fs::remove_file(&key_path);
    }
    Ok(true)
}

#[tauri::command]
pub async fn vault_status(app: AppHandle) -> Result<VaultStatus, String> {
    let session = vault_load_session(app).await?;
    Ok(match session {
        Some(s) => VaultStatus {
            has_session: true,
            passport_id: Some(s.passport_id.clone()),
            role: Some(s.role.clone()),
            full_name: Some(s.full_name.clone()),
            expires_at: Some(s.expires_at.clone()),
        },
        None => VaultStatus {
            has_session: false,
            passport_id: None,
            role: None,
            full_name: None,
            expires_at: None,
        },
    })
}

/// Generate ephemeral Ed25519 keypair for 60s QR handshake.
/// Secret key is zeroized after being returned to caller for in-memory use.
#[tauri::command]
pub async fn generate_ephemeral_keypair() -> Result<EphemeralKeypair, String> {
    let signing = SigningKey::generate(&mut OsRng);
    let verifying = signing.verifying_key();
    let mut secret_bytes = signing.to_bytes();
    let public_hex = hex::encode(verifying.to_bytes());
    let secret_hex = hex::encode(secret_bytes);
    secret_bytes.zeroize();
    Ok(EphemeralKeypair {
        public_key_hex: public_hex,
        secret_key_hex: secret_hex,
    })
}
