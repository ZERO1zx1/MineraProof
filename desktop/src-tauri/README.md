# `desktop/src-tauri/` — Tauri v2 Production & Operator UX Spec (Pool 7 · v7.0)

The Tauri app builds its static operator UI from `frontend/desktop/` into `desktop/dist/`. Run `npm ci` at the repository root, then `cargo check --manifest-path desktop/src-tauri/Cargo.toml`. The Cargo build hook prepares the frontend automatically.

## 1. Tauri v2 SQLite, Stronghold & IPC Security
- **`tauri-plugin-sql` (SQLite):** NEVER send separate JS `BEGIN`/`COMMIT` calls across the 10-connection `sqlx` pool (`SQLITE_BUSY` bug) — bundle atomic SQL or use Rust `#[tauri::command]` with `sqlx::Transaction` ([plugins-workspace#886](https://github.com/tauri-apps/plugins-workspace/issues/886)). Cap WAL memory with `PRAGMA cache_size = -2000;` and periodic `PRAGMA wal_checkpoint(TRUNCATE);`.
- **`tauri-plugin-stronghold`:** Add `[profile.dev.package.scrypt] opt-level = 3` in `Cargo.toml`; ALWAYS call `await stronghold.save()` to flush `vault.hold` to disk; keep Ed25519 keys inside vault procedures ([Tauri Stronghold](https://v2.tauri.app/plugin/stronghold/)).
- **IPC & Platform:** Scope `capabilities/` per explicit window label (never `"*"`); use `@tauri-apps/plugin-http` for Rust-side HTTP (bypasses WebView CORS). Next.js uses `output: 'export'` + `isTauri()` adapter.
  - **Arch Linux Wayland/NVIDIA:** Follow Tauri graphics ladder (`WEBKIT_DISABLE_DMABUF_RENDERER=1` if blank window) ([Tauri Linux Graphics](https://v2.tauri.app/develop/debug/linux-graphics/)).
  - **Windows Mine Sites:** Bundle WebView2 with `webviewInstallMode.type: "offlineInstaller"` (~127 MB) + NSIS installer; warn that uninstaller wipes `%APPDATA%` SQLite unless backed up.
  - **Weighbridge Hardware:** Optional RS-232/USB serial via `tauri-plugin-serialplugin` streaming over `tauri::ipc::Channel`.

## 2. Passwordless 60s Desktop QR / NFC Login UX (Anti-Quishing)
1. Desktop opens `wss://`, generates an ephemeral Ed25519 keypair, proves nonce possession, and locally renders the single-use `mineraproof://ra/<jti>?h=…&fp=…&m=…` QR. The challenge expires after **60 seconds**.
2. Mobile scans QR (or taps NFC for <4 cm physical proximity) → server pushes `pending_ticket` to Desktop.
3. **Anti-Phishing Phone Sheet:** Displays Desktop OS/hostname, IP/location, and **3-digit visual match code** before biometric Ed25519 signature over `(nonce || fingerprint || device_id || timestamp)`.
4. Server verifies registered per-device key, single-use `handshake_token`, and ticket; Desktop stores access/refresh tokens in an Argon2-derived Stronghold snapshot. Fallback login uses registered email/phone + password.

## 3. Weighbridge CSV Import & 5-State Offline Sync Bar UX
- **4-Stage CSV Pipeline:** `File` (drag-drop + downloadable template) → `Map` (saved site presets) → `Validate` (row/cell red error highlighting, e.g., `Gross < Tare`) → `Submit` ("Show error rows only" filter, inline edit, partial import + downloadable error CSV, idempotency key).
- **Keyboard-First:** `Ctrl+S` Save, `Ctrl+N` New Weighment, `Ctrl+F` Search, `?` Shortcut overlay, ≥3:1 focus rings.
- **5-State Sync Bar:** `online` · `reconnecting` · `offline-local` · `resyncing (14/42)` · `error-needs-action` (clickable conflict drawer).


## 4. Production boundaries for sign-in and the offline outbox

- Enter an HTTPS origin only (no URL path, credentials, query or fragment).
  Development sign-in permits only `http://127.0.0.1:8080` or
  `http://localhost:8080`; those are different origins. The local port 18080
  demo is public-read-only. Password, remote ticket, refresh and authorized
  API requests pin the canonical origin before asynchronous work and disable
  native redirects. Stronghold stores one structured token record per origin;
  old unbound token records are never reused. A fresh sign-in is required
  after this upgrade.
- For CSV, sign in as the mine operator, choose the **exact lot** from
  “Миний багцын жагсаалтыг ачаалах” (or enter its UUID), then verify and save
  it online once. The ID, code and license are cached under that origin and
  authenticated account. Offline, unlock the vault and select the saved exact
  lot. Header inspection, column mapping, row corrections, weights, date and
  license checks all run locally; upstream validation at sync is still
  authoritative. Use UTF-8, a full ISO-style time with an explicit UTC offset
  and a single matching MV license per queued file. The size limit is 5 MiB;
  at most 5,000 valid rows may enter one batch.
- SQLite migration 2 preserves old payload bytes, but quarantines unsent
  entries without an origin, actor or exact lot. Do not infer a lot from the
  license: with the original CSV, import again using the verified selection.
  Each new batch pins its exact lot UUID, authenticated operator and origin.
  A malformed batch or a permanent rejection is marked separately and does
  not block later rows. Re-login or transient network failures leave waiting
  batches unchanged; sync uses the same UUID and only accepts a matching
  receipt.
- Desktop regression tests (Node.js 22.13+): from the repository root run
  `node --test frontend/scripts/desktop.test.mjs` and `npm run build:desktop`.
