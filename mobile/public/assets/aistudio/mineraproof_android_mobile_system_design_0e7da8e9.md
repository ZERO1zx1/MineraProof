# MineraProof — Senior-Level Android Mobile System Design & Engineering Context (Zero-Code Spec)

**Архитектурын зарчим:** **Урд талдаа (UI/UX)** цэвэрхэн 4-tab навигаци, 3D Паспорт карт, Profile & Settings — **ар талдаа (Engineering)** жинхэнэ үйлдвэрлэлийн түвшний NFC/Chip криптограф, Android StrongBox/Keystore, шифрлэгдсэн SQLCipher + Offline Outbox state machine, Private LAN TLS pinning.

## 1. End-to-End Системийн Архитектур (Mobile-First, Offline-Capable, Private LAN)

```text
┌────────────────────────────────────────────────────────────────────────────┐
│  PHYSICAL SMART CARD (NXP NTAG 424 DNA · ISO/IEC 14443-4 / Type 4 Tag)     │
│  • 7-byte UID + 24-bit monotonic SDMReadCtr + AES-128 CMAC (SUN)           │
│  • Mutual 3-Pass EV2 Auth (AES-128) + Secure Messaging (Enc + MAC)         │
└─────────────────────────────┬──────────────────────────────────────────────┘
                              │ NFC RF Field (ISO-DEP / APDU)
                              ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  ANDROID CLIENT (Flutter/Dart + Kotlin Platform Channels · arm64-v8a)      │
│  ┌──────────────────────┐ ┌────────────────────────┐ ┌───────────────────┐ │
│  │ 4-Tab Production UI  │ │ Domain & Crypto Engine │ │ Local Persistence │ │
│  │ • Passport (3D Card) │ │ • Keystore / StrongBox │ │ • SQLCipher (AES) │ │
│  │ • Field Ops & GPS    │ │ • Ed25519 + RFC8785    │ │ • Drift ORM       │ │
│  │ • Sync Queue (Diff)  │ │ • BiometricPrompt (C3) │ │ • Outbox Queue    │ │
│  │ • Profile & Settings │ │ • Offline CRL Cache    │ │ • GPS Ring Buffer │ │
│  └──────────────────────┘ └────────────────────────┘ └───────────────────┘ │
│  ┌───────────────────────────────────────────────────────────────────────┐ │
│  │ Transport & Resilience: TLS 1.3 + Cert Pinning · WorkManager Backoff  │ │
│  │ WebSocket (Push Login Challenge) · Foreground GPS Service (10s/25m)   │ │
│  └───────────────────────────────────┬───────────────────────────────────┘ │
└──────────────────────────────────────┼─────────────────────────────────────┘
                                       │ LAN Wi-Fi / USB adb reverse (127.0.0.1:8080)
                                       ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  PRIVATE LOCAL BACKEND (Rust Axum + PostgreSQL 17 — Тусдаа Context)        │
└────────────────────────────────────────────────────────────────────────────┘
```

## 2. Физик Chip / NFC Протокол ба Android HCE Инженерчлэл

### 2.1. Биет Карт Унших (NXP NTAG 424 DNA — SUN / AES-128 CMAC)
1. **NFC Tap (`IsoDep` / NDEF):** Утас картад хүрэхэд NTAG 424 DNA чип динамик NDEF мессеж үүсгэнэ: `uid (7B)` + `ctr (3B, даралт бүрд +1 өснө)` + `cmac (8B, AES-128-CMAC(K_sdm, uid || ctr || file_data))` ([NXP AN12196](https://www.nxp.com/docs/en/application-note/AN12196.pdf)).
2. **Anti-Cloning Шалгалт:** Онлайн үед сервер `K_sdm`-ээр CMAC-ийг баталгаажуулж, `ctr > nfc_last_ctr` шалгана. Хуулбарлагдсан карт хуучин/ижил `ctr` илгээвэл **`422 CLONED_CHIP_DETECTED`** буцаана.
3. **Оффлайн Баталгаажуулалт:** Сүлжээгүй талбай дээр чипний read-only файл доторх байгууллагын `Ed25519` гарын үсэгтэй `<200B` CBOR/COSE (`alg = -19`, RFC 9864) гэрчилгээг утас локал `org_pubkey`-ээр шууд шалгана.

### 2.2. Android HCE (Host Card Emulation — Утас Өөрөө Биет Карт Болох)
* Биет карт байхгүй үед Android апп **Kotlin `HostApduService`** ашиглан `AID: F04D494E45524101` дээр ISO-DEP смарт карт болж ажиллана (Profile хэсгээс `HCE Card Emulation` toggle-оор удирдана).
* Уншигч терминал (эсвэл Desktop USB PC/SC уншигч) `SELECT AID` → `GET CHALLENGE (16B nonce)` илгээхэд утас `BiometricPrompt (Class 3)` баталгаажуулсны дараа `Ed25519(nonce || passport_id || timestamp)` гарын үсэг буцаана.

## 3. Android Дотоод Архитектур (Security, Storage & Offline State Machine)

### 3.1. Техник Хангамжийн Түлхүүр ба Биометр (`Kotlin MethodChannel`)
1. Android StrongBox / TEE дотор `AES-256-GCM` мастер түлхүүр (`setUserAuthenticationRequired(true)`, `BIOMETRIC_STRONG`, `setInvalidatedByBiometricEnrollment(true)`).
2. 32-байт `Ed25519` seed-ийг энэ мастер түлхүүрээр шифрлэж хадгална (`flutter_secure_storage ^11.2.0`, `AndroidOptions.biometric`).
3. Гарын үсэг зурах бүрд хурууны хээ шаардаж, RAM дээр түр тайлж гарын үсэг зурмагц `zeroize` хийнэ. **Zero-Secret APK Policy:** APK дотор `KMS`, `DB`, `NFC_SDM_KEY` орохгүй.

### 3.2. Шифрлэгдсэн Локал Өгөгдлийн Сан (`SQLCipher` + `Drift`)
Бүх оффлайн өгөгдөл **256-бит SQLCipher** шифрлэлттэй SQLite дотор хадгалагдана:

| Локал Хүснэгт | Үндсэн баганууд | Зориулалт |
| :--- | :--- | :--- |
| `local_passport` | `passport_id`, `org_pubkey`, `role`, `contract_no`, `cert_cbor`, `synced_at` | 3D Паспорт дэлгэц болон оффлайн QR/HCE кэш |
| `outbox_queue` | `idempotency_key (UUIDv7)`, `entity_id`, `parent_hash`, `event_type`, `payload_jcs`, `device_sig`, `state`, `retry_count`, `next_retry_at` | Оффлайн үйлдлийн FIFO дараалал (`PENDING` → `IN_FLIGHT` → `SYNCED` / `CONFLICT` / `DEAD_LETTER`) |
| `gps_checkpoints` | `seq`, `lot_code`, `lat`, `lon`, `accuracy_m`, `speed_mps`, `recorded_at_utc`, `device_sig`, `synced` | Foreground service-ээс бичигдэх маршрутын цэгүүд |
| `revocation_cache` | `passport_id`, `revoked_at`, `crl_version` | Сүлжээгүй үед хүчингүй болсон карт/ажилтныг таних локал жагсаалт |

### 3.3. Оффлайн Синк State Machine (Zero Data Loss, Zero Silent Overwrite)
1. **Atomic Write:** Талбай дээр үйлдэл хийх бүрд `Drift` нэг SQLite транзакц дотор локал төлөв + `outbox_queue` бичлэгийг `RFC 8785 JCS` + `Ed25519` гарын үсэгтэйгээр хамт бичнэ.
2. **Exponential Backoff & Jitter:** `WorkManager` + `connectivity_plus` сүлжээ орсныг мэдрээд `1s → 2s → 4s → max 60s` интервалаар `POST /api/v1/sync/push` руу FIFO дарааллаар (batch = 50) илгээнэ.
3. **Conflict Handling (`409 SYNC_CONFLICT`):** Сервер дээрх `curr_hash` зөрвөл чимээгүй дарахгүй — бичлэгийг `CONFLICT` төлөвт шилжүүлж `Sync` таб дээр 2 баганат Diff-ээр шийднэ.

## 4. Production Mobile UI/UX — 4-Tab Навигаци, Profile & Settings

Өмнөх дан ганц карттай загвараас ялгаатай нь бодит аюулгүй байдлын аппын бүрэн бүтэцтэй (`#0B0F17` OLED суурь, `#111827` карт, `#F59E0B` зэс акцент):

1. **Tab 1 · `Passport` (Үндсэн Нүүр):**
   - Дээд бар: `MineraProof` + `LAN` / `OFFLINE` статус + мэдэгдлийн хонх.
   - Төвд: Гироскоп/хуруугаар эргэдэг **3D Employee Contract Passport** карт (`B. Bat-Erdene · Lab Auditor · #MP-2026-014`).
   - Картын доор: **`NFC Tap`**, **`Approve Login`** (60 сек, 3 оронтой код + хурууны хээ), **`Scan QR`** 3 хурдан товч + доод талд **`Recent Activity`** сүүлийн үйлдлүүд.
2. **Tab 2 · `Field` (Талбайн Ажиллагаа):**
   - Идэвхтэй багцын карт (`Lot MP-2026-0418`, `Net Weight`, `Truck Plate`, `Gate`) + **`GPS Route Tracker`** (`10s / 25m signed`, HyperOS background хамгаалалттай) + том **`Sign & Save to SQLCipher`** товч.
3. **Tab 3 · `Sync` (Оффлайн Дараалал & Зөрчил):**
   - FIFO дараалалд хүлээгдэж буй бичлэгүүд (`Pending Sync`) болон `409 Sync Conflict` гарсан бичлэгийг **`Compare & Resolve`** хийх дэлгэц.
4. **Tab 4 · `Profile` + `Settings` (Ажилтны Профайл & Системийн Тохиргоо):**
   - **Profile:** Ажилтны гэрээний статус (`Active`), **Bound Hardware & Keys** (`NTAG 424 DNA · Counter #0042`, `StrongBox Biometric Key · Active`, **`HCE Card Emulation`** switch), мөн **`Active Sessions`** жагсаалт (`GET /api/v1/sessions` — Arch Linux Workstation, Weighbridge PC #2) ба зайнаас **`Sign Out`** хийх.
   - **Settings (Баруун дээд араанаас нээгдэнэ):**
     - *Connection:* Private Server URL (`192.168.10.5:8080`), TLS Certificate Pinning статус.
     - *Security:* StrongBox Biometric Lock toggle, **Auto-Lock Timer** (`1 min`), SQLCipher 256-bit статус.
     - *Offline & Field:* Background FIFO Sync toggle, GPS Interval (`10s / 25m`), **Battery Optimization Exempt** шалгалт.
     - *Preferences:* Хэл (`Монгол / EN`).

## 5. SDK, Toolchain, Native Libraries & Packaging Stack

| Давхарга | SDK / Сан / Toolchain | Хувилбар ба Зориулалт |
| :--- | :--- | :--- |
| **Android Platform SDK** | Android SDK `compileSdk 35` / `targetSdk 35` / `minSdk 26` | Android 8.0+ (StrongBox/KeyStore `AES-256-GCM` & `BiometricPrompt` шаардлага) |
| **Android NDK & ABI** | Android NDK `r27+` (`abiFilters: arm64-v8a`) | SQLCipher native `.so` build, орчин үеийн утасны хөнгөн APK |
| **Android Build Tools** | JDK `17` (Temurin/OpenJDK), Gradle `8.x`, AGP `8.x`, Kotlin `2.x`, ADB Platform Tools | Native Kotlin channel compile, `adb reverse`, `scrcpy` |
| **Android Jetpack & OS APIs** | `android.nfc` (`IsoDep`, `HostApduService`), `androidx.biometric:biometric`, `android.security.keystore` (`StrongBox`), `androidx.work:work-runtime-ktx` | NFC NTAG 424 DNA + HCE карт эмуляци, Class 3 биометр, hardware key store, background sync |
| **Flutter & Dart SDK** | Flutter `3.24+` / Dart `3.5+` (Impeller rendering engine) | 60fps 3D Passport карт + 4-tab UI |
| **Flutter Storage & Crypto** | `drift`, `drift_dev`, `sqlcipher_flutter_libs`, `flutter_secure_storage ^11.2.0`, `cryptography`, `cbor`, `uuid` | 256-бит шифрлэгдсэн SQLite, StrongBox seed хадгалалт, Ed25519, COSE `<200B`, UUIDv7 |
| **Flutter Hardware & Net** | `nfc_manager`, `mobile_scanner` (CameraX), `sensors_plus`, `geolocator`, `flutter_foreground_task`, `dio`, `web_socket_channel`, `connectivity_plus`, `workmanager` | NFC/QR/Gyroscope/GPS + TLS pinning + WebSocket + FIFO offline sync |
| **Release & Security QA** | Release APK (`arm64-v8a`) + `sha256sum` + `strings`/`apktool` CI check | APK дотор нууц түлхүүр алдагдаагүйг автоматаар шалгаж гаргах |

## 6. Бүрэн Хавтас ба Файлын Бүтэц (`mobile/` · ~4,200–5,200 мөр)

```text
mobile/                                         # Android App (Flutter/Dart + Kotlin Native Channels)
├── pubspec.yaml                                # drift, sqlcipher_flutter_libs, flutter_secure_storage, nfc_manager, mobile_scanner, geolocator, dio
├── README.md                                   # ADB reverse, Private CA pinning & Release APK заавар
│
├── android/
│   └── app/src/main/
│       ├── AndroidManifest.xml                 # NFC, HCE, FOREGROUND_SERVICE_LOCATION, USE_BIOMETRIC
│       ├── res/xml/
│       │   ├── apduservice.xml                 # HCE AID registration (F04D494E45524101)
│       │   └── network_security_config.xml     # Local LAN Private CA + Certificate Pinning
│       └── kotlin/mn/mineraproof/app/
│           ├── MainActivity.kt                 # MethodChannel bridge (Biometric StrongBox + HCE + Battery Exempt)
│           ├── StrongBoxKeyManager.kt          # Hardware-backed AES-256-GCM master key (BIOMETRIC_STRONG)
│           └── PassportHceService.kt           # HostApduService (утас өөрөө ISO-DEP NFC карт болох)
│
├── lib/
│   ├── main.dart                               # App bootstrap, SQLCipher init, WorkManager, Auto-Lock lifecycle
│   ├── app_shell.dart                          # 4-Tab Bottom Navigation (Passport, Field, Sync badge, Profile)
│   ├── core/
│   │   ├── config/
│   │   │   └── app_config.dart                 # API_BASE_URL (default: http://127.0.0.1:8080, 0 secrets)
│   │   ├── crypto/
│   │   │   ├── ed25519_signer.dart             # Strict Ed25519 signing + RAM zeroize
│   │   │   ├── jcs_canonicalizer.dart          # RFC 8785 deterministic JSON canonicalizer
│   │   │   └── cose_verifier.dart              # Offline <200B COSE_Sign1 (alg=-19) & Base45 QR codec
│   │   ├── nfc/
│   │   │   ├── ntag424_reader.dart             # IsoDep NTAG 424 DNA NDEF/SUN parser (uid, ctr, cmac)
│   │   │   └── hce_channel.dart                # Dart ↔ PassportHceService.kt bridge + enable/disable state
│   │   └── security/
│   │       ├── biometric_gate.dart             # Class 3 Fingerprint gate + Auto-Lock timer (1 min)
│   │       └── clock_drift_guard.dart          # Offline clock-tampering detector (/health server_utc)
│   ├── data/
│   │   ├── local/
│   │   │   ├── app_database.dart               # Drift + SQLCipher 256-bit encrypted SQLite
│   │   │   ├── tables.dart                     # local_passport, outbox_queue, gps_checkpoints, revocation_cache
│   │   │   └── outbox_dao.dart                 # Atomic transaction write + FIFO dequeue + conflict mark
│   │   ├── remote/
│   │   │   ├── api_client.dart                 # Dio + TLS pinning + EdDSA JWT refresh + Idempotency-Key
│   │   │   └── auth_ws_client.dart             # WebSocket (/mobile/auth/stream) + 30s heartbeat
│   │   └── sync/
│   │       ├── sync_engine.dart                # Exponential backoff (1s→60s) + 409 CONFLICT state machine
│   │       └── gps_foreground_service.dart     # 10s/25m signed GPS buffer (HyperOS battery safe)
│   ├── features/
│   │   ├── passport/
│   │   │   ├── passport_3d_screen.dart         # 3D Card + Quick Actions (NFC/Login/QR) + Recent Activity
│   │   │   ├── passport_card_3d_widget.dart    # Gyro/touch Matrix4 3D card renderer (front & back)
│   │   │   └── activation_screen.dart          # 1-time contract invite bind + keygen
│   │   ├── field_ops/
│   │   │   ├── field_work_screen.dart          # Active Lot + GPS Route Tracker + Sign & Save to SQLCipher
│   │   │   └── qr_nfc_scanner_screen.dart      # CameraX QR + NFC dual scanner
│   │   ├── sync_queue/
│   │   │   ├── sync_queue_screen.dart          # Pending Outbox FIFO list + 409 Conflict Compare & Resolve
│   │   │   └── login_approval_sheet.dart       # 60s countdown + 3-digit match code + fingerprint Sign
│   │   └── profile_settings/
│   │       ├── profile_screen.dart             # Contract status, NTAG 424/StrongBox/HCE, Active Sessions Sign Out
│   │       └── settings_screen.dart            # Connection/TLS Pin, Security/Auto-Lock, Offline/GPS, Language
│   └── shared/
│       ├── theme/app_theme.dart                # Dark OLED (#0B0F17), Copper (#F59E0B), 56-64dp thumb CTAs
│       └── widgets/sync_status_pill.dart       # Persistent top LAN / OFFLINE / Queued indicator
│
└── test/
    ├── crypto_jcs_test.dart                    # Cross-language RFC 8785 & COSE golden vectors
    ├── outbox_sync_test.dart                   # Offline FIFO + 409 conflict + retry tests
    └── ntag424_parser_test.dart                # NXP AN12196 SUN vector parsing test
```