# MineraProof — Senior-Level Desktop App System Design & Engineering Context (Tauri v2 · Zero-Code Spec)

**Хамрах хүрээ:** Зөвхөн **MineraProof Desktop App** (**Tauri v2** — Arch Linux / Windows, `Rust` core + цэвэрхэн `Frontend` UI). Компанийн **Private Local Backend** (`API_BASE_URL`, анхдагч `http://127.0.0.1:8080`), **Mobile 3D Паспорт**, болон **USB NFC уншигчтай** хамтран ажиллах, оффис/хяналтын өрөөний үндсэн клиент.

---

## 1. Архитектурын Зарчим ба Хилийн Зааг

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│  MINERAPROOF DESKTOP APP (Tauri v2 · Arch Linux / Windows)                   │
│  ┌─────────────────────────┐  IPC invoke()   ┌─────────────────────────────┐ │
│  │  App Shell & UI Layer   │ ◄─────────────► │  Rust Core (src-tauri/)     │ │
│  │  • Fixed Left Sidebar   │                 │  • Stronghold Vault (Keys)  │ │
│  │  • Top Ctrl+K / SyncBar │                 │  • Native SHA-256 & %%EOF   │ │
│  │  • Overview & PDF Check │                 │  • SQLite (sqlx atomic Tx)  │ │
│  │  • Weighbridge CSV/COM  │                 │  • Rust HTTP (Zero CORS)    │ │
│  │  • Profile & Settings   │                 │  • PC/SC USB NFC + Serial   │ │
│  └─────────────────────────┘                 └──────────────┬──────────────┘ │
└─────────────────────────────────────────────────────────────┼────────────────┘
                                                              │
     ┌────────────────────────────┬───────────────────────────┴────────────────┐
     │ USB PC/SC (NTAG424 / HCE)  │ WebSocket (60s Challenge) + LAN REST       │
     ▼                            ▼                                            ▼
[ Physical Chip / HCE ]   [ Mobile 3D Passport ]               [ Private Local Backend ]
```

### 4 Хатуу Инженерчлэлийн Дүрэм
1. **Zero Server Secrets in Binary:** Desktop апп дотор `DATABASE_URL`, `KMS_KEK_SECRET`, `NFC_SDM_KEY`, `GEMINI_API_KEY`, `RESEND`/`SENDSMS` түлхүүр **хэзээ ч байхгүй** — зөвхөн `API_BASE_URL` болон Stronghold дотор хадгалсан хэрэглэгчийн сессийн токен байна.
2. **Rust-Side HTTP Only (`@tauri-apps/plugin-http`):** WebView доторх `fetch()` нь Linux/Windows дээр CORS болон `Secure` cookie асуудал гаргадаг тул бүх backend дуудлагыг Rust-side HTTP plugin-ээр дамжуулна.
3. **Single Reproducible UI Build:** Desktop UI нь тусдаа гар аргаар бичсэн хуучин `index.html` биш, үндсэн `frontend/`-ээс `output: 'export'`-оор build хийгддэг цэвэрхэн, давтагдахуйц багц байна.
4. **Zero-Clutter Front, Heavyweight Back:** Дэлгэц дээр илүүц шошго, түүхий JSON огт гаргахгүй (зөвхөн далд `Техникийн дэлгэрэнгүй ▸` товчоор нээгдэнэ).

---

## 2. Нууц Үггүй Нэвтрэлт (Mobile 60s QR + USB NFC Reader)

1. **60 Секундийн Mobile QR Handshake (Үндсэн арга):**
   - Desktop асаад `WS /api/v1/auth/remote-ws` (эсвэл корпорацийн firewall дээр SSE fallback) нээж, санамсаргүй `Ed25519` түр түлхүүр + `desktop_fingerprint` үүсгэнэ.
   - Дэлгэц дээр **QR код**, **3 оронтой тулгах код (`482`)**, **60 секундийн тоолуур**, төхөөрөмжийн нэр (`Arch Linux · 127.0.0.1`) харагдана.
   - Ажилтан Android Mobile 3D Паспорт дээрээ `482` таарч байгааг хараад хурууны хээгээр гарын үсэг зурна → Desktop нэг удаагийн `ticket` авч `POST /api/v1/auth/remote-login`-оор session авна.
2. **USB NFC / Smart Card Tap (PC/SC — Оффис/Шалган нэвтрүүлэх цэг):**
   - Компьютерт USB NFC уншигч (ACR122U / ACR1252U) залгасан үед Rust `pcsc` модуль автоматаар идэвхжинэ (`POST /api/v1/auth/nfc-login`).
   - Ажилтан биет **NXP NTAG 424 DNA** картаа эсвэл **Android HCE** (`AID: F04D494E45524101`) утсаа уншигчид хүргэхэд APDU challenge-response хийж шууд нэвтэрнэ.
3. **Stronghold Persistence:** Аль ч аргаар авсан session токеныг **Tauri Stronghold** дотор хадгалаад заавал `stronghold.save()` дуудаж дискэнд баталгаажуулна (`60s` дуусвал WebSocket `4003` хааж автоматаар шинэчилнэ).

---

## 3. Desktop UI/UX — Production App Shell, Navigation & 6 Үндсэн Хэсэг

**Визуал систем:** Бараан Slate (`#0B0F17`), elevated карт (`#111827`), `1px` хүрээ (`#1E293B`), зэс акцент (`#F59E0B`), ногоон `VERIFIED` (`#10B981`), улаан `TAMPERED/VOIDED` (`#EF4444`), `Inter` + `JetBrains Mono` (`tabular-nums`), гарын товчлол (`Ctrl+K` хайлт, `Ctrl+V` PDF шалгах, `Ctrl+S` локал хадгалах).

### Байнгын App Shell (Fixed Sidebar + Top Bar)
- **Зүүн Fixed Sidebar (`220px`):** Дээд талд `MineraProof` лого + байршлын сонголт (`Private LAN · Mine HQ`); үндсэн цэс: **`Overview`**, **`PDF Verifier`**, **`Weighbridge`**, **`Audit Log`**; доод буланд бэхэлсэн **`Settings`** болон хэрэглэгчийн **`Profile`** мөр (`B. Bat-Erdene · Lab Auditor`).
- **Дээд Top Bar:** `Ctrl+K` глобал хайлт + **5-Төлөвт Sync Drawer** товч (`ONLINE` / `RECONNECTING` / `OFFLINE_LOCAL` / `RESYNCING` / `ERROR_NEEDS_ACTION`).

### 6 Үндсэн Дэлгэц
1. **`LoginView` (Нэвтрэлт):** Төвдөө QR + 3 оронтой код + 60s тоолуур, USB NFC уншигч илэрвэл `Картаа уншигчид хүргэнэ үү` статус + дотоод серверийн хаяг тохируулах товч.
2. **`OverviewView` (Тойм & Ажлын самбар):** 3 KPI карт (`Active Lots`, `Verified PDFs`, `Outbox Queue`) + багцын хүснэгт + баруун талын Detail Inspector (`SHA-256`, `Revision`, `LAB_AUDITOR`/`CUSTOMS_BUYER` эрхэд таарсан үйлдэл).
3. **`PassportVerifyView` (1-Байт PDF Шалгагч):** 2 баганат бүтэц — зүүн талд Drag-Drop/`Ctrl+V` бүс ба сүүлд шалгасан файлуудын жагсаалт, баруун талд `<5 ms` Rust `hash_local_pdf` үр дүн (`VERIFIED` / `SUPERSEDED` / `TAMPERED` / `VOIDED`, `%PDF-`/`%%EOF`/`ByteRange` шалгалт, 64 тэмдэгт хэш харьцуулалт).
4. **`WeighbridgeView` (Жинлүүрийн Импорт):** 4 шат (`Input [CSV/COM]` → `Map [Saved Preset]` → `Validate [Inline Edit + Error CSV]` → `Queue & Sync` атом SQLite transaction).
5. **`ProfileView` (Ажилтны Профайл & Active Sessions):**
   - **Identity Block:** Овог нэр, албан тушаал, гэрээний дугаар (`#MP-2026-014`), `Active Contract` төлөв.
   - **Bound Hardware Passport:** Холбогдсон биет `NTAG 424 DNA` чипний UID ба сүүлийн `Monotonic Counter` статус.
   - **Active Sessions & Devices:** Одоо нэвтэрсэн бүх төхөөрөмжийн жагсаалт (`GET /api/v1/sessions` — Arch Linux, Android 3D Passport, Weighbridge PC) болон зайнаас **`Revoke`** хийх (`DELETE /api/v1/sessions/:id`).
6. **`SettingsView` (Тохиргоо — 2 Баганат Бүтэц):**
   - `General`: Хэл (`Монгол / EN`), харагдац, гарын товчлол.
   - `Local Server & TLS`: `API_BASE_URL` (`https://192.168.10.5:8080` эсвэл `http://127.0.0.1:8080`), Private CA TLS Pin баталгаажуулалт.
   - `Hardware (NFC & Serial)`: USB PC/SC уншигч (`ACS ACR1252U`) идэвхжүүлэх + жинлүүрийн COM/TTY порт (`/dev/ttyUSB0 · 9600 baud`).
   - `Stronghold Vault`: Идэвхгүй үед түгжих хугацаа (`Auto-lock 15 min`), `Wipe Local Session`.
   - `Offline SQLite`: Outbox дараалал цэвэрлэх, локал кэш хэмжээ.

---

## 4. Локал Хадгалалт, Stronghold & Tauri v2 Аюулгүй Байдлын Гэрээ

### 4.1. Локал SQLite (`tauri-plugin-sql` + `sqlx`) — Transaction Pool Хамгаалалт
- Tauri v2 `tauri-plugin-sql` дээр `BEGIN`/`COMMIT`-ийг тусдаа `execute()` дуудлагаар хийвэл connection pool дээр хуваагдаж гацдаг тул **бүх атом үйлдлийг Rust command доторх нэг `sqlx::Transaction`-оор** гүйцэтгэнэ.
- **4 Локал Хүснэгт:** `cached_lots`, `desktop_outbox` (`idempotency_key UUIDv7`, `parent_hash`, `payload_jcs`, `state`), `weighbridge_presets`, `audit_cache`.

### 4.2. Stronghold Key Vault & Capabilities (Least Privilege)
- **Stronghold:** Access/Refresh token болон Desktop `Ed25519` түлхүүрийг зөвхөн `tauri-plugin-stronghold` дотор хадгалж, `logout` эсвэл `REVOKED` ирэхэд `zeroize` хийж бүрэн арчина.
- **Capabilities (`src-tauri/capabilities/default.json`):** Зөвхөн `core`, `http` (зөвхөн `API_BASE_URL` allowlist!), `sql`, `stronghold`, `dialog` зөвшөөрнө. Shell (`tauri-plugin-shell`) болон дурын файлын системд бичих эрх **100% хаалттай**.
- **CSP (`tauri.conf.json`):** `APP_ENV=local` дээр `http://127.0.0.1:8080` болон `ws://127.0.0.1:8080`-ийг зөвшөөрч, `upgrade-insecure-requests` тавихгүй.

---

## 5. SDK, Toolchain, Hardware Drivers & Packaging Stack

| Давхарга | SDK / Crate / Багц | Хувилбар ба Зориулалт |
| :--- | :--- | :--- |
| **Core Build Toolchain** | `rustup` (`rustc` / `cargo`), Node.js LTS, `pnpm` эсвэл `npm` | Rust `1.85+` stable, Node `22 LTS` |
| **Tauri v2 Core SDK** | `tauri`, `@tauri-apps/cli`, `@tauri-apps/api` | `v2.x` — IPC `invoke()`, event listener, native window |
| **Tauri Official Plugins** | `tauri-plugin-http`, `tauri-plugin-sql`, `tauri-plugin-stronghold`, `tauri-plugin-dialog` | Rust-side HTTP/TLS (zero CORS), локал SQLite, Stronghold key vault, native dialog (**`shell` хориотой**) |
| **Rust Crypto & Security** | `ed25519-dalek`, `sha2`, `hex`, `zeroize`, `uuid` (`v7`) | Strict Ed25519, 1-байт PDF SHA-256, RAM арчилт, monotonic Idempotency-Key |
| **Rust Async, DB & Net** | `tokio`, `sqlx` (`sqlite`), `tokio-tungstenite`, `reqwest`, `csv`, `serde` | Атом SQLite transaction, 60s WebSocket handshake, streaming CSV |
| **USB NFC / Smart Card SDK** | `pcsc` (Rust PC/SC wrapper) | ACR122U / ACR1252U USB NFC уншигчаар NTAG 424 DNA болон Android HCE (`ISO 14443-4` APDU) унших |
| **Жинлүүрийн Serial SDK** | `serialport` (Rust cross-platform COM/TTY) | RS-232 / USB-to-Serial жинлүүрээс жингийн утга шууд унших |
| **Arch Linux System SDK** | `base-devel`, `webkit2gtk-4.1`, `openssl`, `librsvg`, `libappindicator-gtk3`, `pcsclite`, `ccid`, `patchelf` | WebView runtime + USB NFC daemon (`systemctl enable --now pcscd.service`) |
| **Windows 10/11 System SDK** | Microsoft Edge **WebView2 Runtime SDK**, VS C++ Build Tools (MSVC x64), Windows `SCardSvr` (WinSCard API), NSIS / WiX | WebView2 rendering, native compile, USB smart card service, `.exe`/`.msi` савлагаа |
| **Release Packaging** | Arch Linux: `.AppImage` / `.tar.zst` · Windows: `.msi` / `.exe` (NSIS) | `sha256sum` дагалдах checksum + Zero-Secret binary шалгалт |

---

## 6. Бүрэн Хавтас ба Файлын Бүтэц (`desktop/` · ~3,000–3,800 мөр)

```text
desktop/
├── package.json                                # @tauri-apps/cli v2, @tauri-apps/api, plugin JS bindings
├── README.md                                   # Arch Linux (webkit2gtk-4.1 + pcsclite) & Windows build заавар
│
├── src-tauri/                                  # Rust Native Core (~1,200–1,500 мөр)
│   ├── Cargo.toml                              # tauri 2, plugins (http/sql/stronghold/dialog), sqlx, ed25519-dalek, sha2, zeroize, pcsc, serialport
│   ├── build.rs
│   ├── tauri.conf.json                         # Window 1200×760 Dark, frontendDist, Local-safe CSP
│   ├── capabilities/
│   │   └── default.json                        # Least-privilege allowlist (zero shell access)
│   └── src/
│       ├── main.rs                             # Entry point
│       ├── lib.rs                              # Plugin init + invoke_handler registration
│       ├── commands/
│       │   ├── auth_vault.rs                   # Stronghold save/load/wipe + auto-lock + ephemeral Ed25519 keygen
│       │   ├── nfc_pcsc.rs                     # PC/SC USB reader watcher + NTAG 424 DNA / HCE APDU bridge
│       │   ├── pdf_verifier.rs                 # Native SHA-256 + %PDF-/%%EOF/ByteRange shadow-attack check
│       │   ├── sqlite_outbox.rs                # Single-connection atomic sqlx::Transaction outbox + conflict mark
│       │   ├── weighbridge_csv.rs              # Streaming CSV parser + preset validator + Error CSV export
│       │   ├── weighbridge_serial.rs           # RS-232 / USB COM port listener (serialport crate)
│       │   └── audit_verify.rs                 # Native SHA-256 audit hash-chain verifier
│       └── net/
│           └── api_bridge.rs                   # Rust-side HTTP + WS reconnect + Idempotency-Key injector
│
└── ui/ (эсвэл frontend/ static export)         # Clean Production Desktop UI (~1,800–2,300 мөр)
    ├── shell/
    │   ├── AppShell.tsx                        # Fixed 220px Sidebar + Top Command/Sync Bar
    │   └── CommandSearchModal.tsx              # Ctrl+K global lot/contract/file search
    ├── login/
    │   ├── RemoteQrLogin.tsx                   # 60s QR + 3-digit match code + server URL settings
    │   └── UsbNfcTapBanner.tsx                 # Auto-appears when PC/SC USB reader is connected
    ├── overview/
    │   └── OverviewDashboard.tsx               # 3 KPI cards + Mineral Lots table + Right Inspector
    ├── verify/
    │   └── NativePdfVerifier.tsx               # 2-column Dropzone/History + invoke('hash_local_pdf')
    ├── weighbridge/
    │   ├── CsvImportWizard.tsx                 # 4-stage: File/COM → Map (Presets) → Validate → Queue & Sync
    │   └── InlineRowEditor.tsx                 # Error cell highlighting + Error CSV download
    ├── profile/
    │   ├── EmployeeProfileView.tsx             # Contract Identity + Bound NTAG 424 Hardware Card
    │   └── ActiveSessionsList.tsx              # GET/DELETE /api/v1/sessions remote device revoke
    ├── settings/
    │   ├── SettingsLayout.tsx                  # 2-column settings nav (General, LAN/TLS, Hardware, Vault, SQLite)
    │   └── HardwareAndServerPanel.tsx          # API_BASE_URL TLS pin, PC/SC toggle, Serial COM, Auto-lock
    └── sync/
        ├── SyncStatusBar.tsx                   # 5-state sync indicator + keyboard shortcut hints
        └── ConflictResolverDrawer.tsx          # 409 SYNC_CONFLICT local vs server head resolver
```

---

## 7. Arch Linux & Windows Шалгах Хуудас (Pre-Release Verification)
1. **Arch Linux Runtime & NFC Daemon:** `webkit2gtk-4.1`, `openssl`, `librsvg`, `pcsclite`, `ccid` суулгаад `pcscd.service` асаана (`WEBKIT_DISABLE_DMABUF_RENDERER=1` fallback шалгана).
2. **Offline Resilience Test:** Сүлжээ салгаад жинлүүрийн CSV импорт хийх → аппыг хааж дахин нээхэд SQLite outbox хадгалагдсан байх → сүлжээ залгамагц автоматаар синк хийж `ONLINE` болох.
3. **1-Byte Tamper & Shadow Attack Test:** PDF-ийн 1 байт өөрчлөхөд `<5 ms` дотор `TAMPERED` асах; `VOIDED` багц дээр `APPROVE` товч идэвхгүй байх.
4. **Profile Session Revoke & Stronghold Test:** Profile хэсгээс өөр төхөөрөмжийг `Revoke` хийхэд тухайн сесс шууд хаагдах; `Wipe Local Session` хийхэд Stronghold бүрэн цэвэрлэгдэх.