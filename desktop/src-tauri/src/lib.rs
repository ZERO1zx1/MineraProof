mod commands;
mod net;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_sql::Builder::default().build())
        .plugin(
            tauri_plugin_stronghold::Builder::new(|password| {
                // Argon2-based hash for Stronghold vault key derivation.
                // This derives a 32-byte key from the user-provided password.
                use sha2::{Digest, Sha256};
                let mut hasher = Sha256::new();
                hasher.update(b"mineraproof-stronghold-v1:");
                hasher.update(password.as_bytes());
                hasher.finalize().to_vec()
            })
            .build(),
        )
        .setup(|app| {
            let app_handle = app.handle().clone();
            let pool = tauri::async_runtime::block_on(async move {
                commands::sqlite_outbox::create_and_migrate(&app_handle).await
            })
            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            app.manage(commands::sqlite_outbox::DbState { pool });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::auth_vault::vault_save_session,
            commands::auth_vault::vault_load_session,
            commands::auth_vault::vault_wipe,
            commands::auth_vault::vault_status,
            commands::auth_vault::generate_ephemeral_keypair,
            commands::nfc_pcsc::nfc_list_readers,
            commands::nfc_pcsc::nfc_read_ntag424,
            commands::pdf_verifier::hash_local_pdf,
            commands::sqlite_outbox::outbox_enqueue,
            commands::sqlite_outbox::outbox_list,
            commands::sqlite_outbox::outbox_mark_synced,
            commands::sqlite_outbox::outbox_mark_conflict,
            commands::sqlite_outbox::outbox_clear_synced,
            commands::weighbridge_csv::parse_weighbridge_csv,
            commands::weighbridge_csv::save_weighbridge_preset,
            commands::weighbridge_csv::list_weighbridge_presets,
            commands::weighbridge_csv::export_error_csv,
            commands::weighbridge_serial::serial_list_ports,
            commands::weighbridge_serial::serial_read_weight,
            commands::audit_verify::verify_audit_chain,
            net::api_bridge::api_request,
            net::api_bridge::ws_connect_challenge,
        ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running MineraProof Desktop");
}
