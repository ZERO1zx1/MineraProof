#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::Manager as _;
    let migrations = vec![
        tauri_plugin_sql::Migration {
            version: 1,
            description: "desktop offline outbox",
            sql: r#"
          create table if not exists weighbridge_outbox (
            id text primary key,
            payload_json text not null,
            state text not null check(state in ('QUEUED_LOCAL','SYNCED_SERVER','ERROR_NEEDS_ACTION')),
            created_at_utc text not null
          );
          create table if not exists session_metadata (
            singleton integer primary key check(singleton = 1),
            role text not null,
            updated_at_utc text not null
          );
        "#,
            kind: tauri_plugin_sql::MigrationKind::Up,
        },
        tauri_plugin_sql::Migration {
            version: 2,
            description: "bind weighbridge outbox to exact lot, origin and user",
            sql: include_str!("../migrations/0002_bind_weighbridge.sql"),
            kind: tauri_plugin_sql::MigrationKind::Up,
        },
    ];
    tauri::Builder::default()
        .plugin(tauri_plugin_http::init())
        .plugin(
            tauri_plugin_sql::Builder::default()
                .add_migrations("sqlite:mineraproof-desktop.db", migrations)
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            app.handle().plugin(
                tauri_plugin_stronghold::Builder::with_argon2(
                    &data_dir.join("stronghold-salt.bin"),
                )
                .build(),
            )?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running MineraProof desktop");
}
