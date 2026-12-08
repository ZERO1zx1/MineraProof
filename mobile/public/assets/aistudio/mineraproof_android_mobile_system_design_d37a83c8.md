# MineraProof — Senior-Level Android Mobile & Private Local Backend System Design

**Архитектурын зарчим:** **Урд талдаа (UI/UX)** илүүц шошгогүй, цэвэрхэн 3D карт ба хурдан үйлдэл — **ар талдаа (Engineering)** жинхэнэ үйлдвэрлэлийн түвшний NFC/Chip криптограф, Android StrongBox/Keystore, шифрлэгдсэн SQLCipher + Offline Outbox state machine, mTLS, Event-Sourced Private Backend.

## 1. End-to-End Системийн Архитектур (Mobile-First, Offline-Capable, Private LAN)

```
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
│  │ Presentation Layer   │ │ Domain & Crypto Engine │ │ Local Persistence │ │
│  │ • 3D Passport (Imp.) │ │ • Keystore / StrongBox │ │ • SQLCipher (AES) │ │
│  │ • Clean 3-Screen UX  │ │ • Ed25519 + RFC8785    │ │ • Drift ORM       │ │
│  │ • HCE Card Emulation │ │ • BiometricPrompt (C3) │ │ • Outbox Queue    │ │
│  │ • CameraX QR Scanner │ │ • Offline CRL Cache    │ │ • GPS Ring Buffer │ │
│  └──────────────────────┘ └────────────────────────┘ └───────────────────┘ │
│  ┌───────────────────────────────────────────────────────────────────────┐ │
│  │ Transport & Resilience: TLS 1.3 + Cert Pinning · WorkManager Backoff  │ │
│  │ WebSocket (Push Login Challenge) · Foreground GPS Service (10s/25m)   │ │
│  └───────────────────────────────────┬───────────────────────────────────┘ │
└──────────────────────────────────────┼─────────────────────────────────────┘
                                       │ LAN Wi-Fi / USB adb reverse (127.0.0.1:8080)
                                       ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  PRIVATE LOCAL BACKEND (Single Self-Hosted Rust Axum + PostgreSQL 17)      │
│  ├── Edge Guard: TLS/mTLS · Token-Bucket Rate Limit · Strict EdDSA JWT     │
│  ├── Identity & Chip Service: NTAG 424 DNA SDM/CMAC Verifier · Key Binding │
│  ├── Remote Auth Broker: 60s Challenge FSM + 3-Digit Anti-Quishing Code    │
│  ├── Sync & Conflict Engine: Idempotency Store · parent_hash Optimistic    │
│  ├── Event Store & Audit: Append-Only SHA-256 Hash Chain (Advisory Lock)   │
│  └── Optional Extension Hook: ZK-SNARK / On-Chain Hash Anchor Adapter      │
└────────────────────────────────────────────────────────────────────────────┘

```

## 2. Физик Chip / NFC Протокол ба Android HCE Инженерчлэл

Биет Паспорт карт нь энгийн статик UID уншдаг хямд карт **биш** (энгийн UID-г 5 секундэд хуулбарладаг). Систем хоёр горимыг дэмжинэ:

### 2.1. Биет Карт Унших (NXP NTAG 424 DNA — SUN / AES-128 CMAC)

1. **NFC Tap (`IsoDep` / NDEF):** Утас картад хүрэхэд NTAG 424 DNA чип динамик NDEF мессеж үүсгэнэ: `uid (7B)` + `ctr (3B, даралт бүрд +1 өснө)` + `cmac (8B, AES-128-CMAC(K_sdm, uid || ctr || file_data))`.

2. **Anti-Cloning Шалгалт:**

   * Онлайн үед сервер `K_sdm` (KMS-ээр хамгаалагдсан, APK дотор хэзээ ч байхгүй!) түлхүүрээр CMAC-ийг баталгаажуулж, `ctr > passports.nfc_last_ctr` гэдгийг атомик `UPDATE ... WHERE nfc_last_ctr < $ctr`-ээр шалгана.

   * Хэрэв хуулбарлагдсан карт хуучин эсвэл ижил `ctr` илгээвэл **`422 CLONED_CHIP_DETECTED`** буцааж аудит логт бичнэ.

3. **Оффлайн Баталгаажуулалт:** Сүлжээгүй талбай дээр чипний read-only файл дотор хадгалагдсан байгууллагын `Ed25519` гарын үсэгтэй `<200B` CBOR/COSE (`alg = -19`, RFC 9864) гэрчилгээг утас локал `org_pubkey`-ээр шууд шалгана.

### 2.2. Android HCE (Host Card Emulation — Утас Өөрөө Биет Карт Болох)

* Биет карт байхгүй эсвэл гээгдсэн үед Android апп **Kotlin `HostApduService`** ашиглан `AID: F04D494E45524101` дээр ISO-DEP смарт карт болж ажиллана.

* Уншигч терминал `SELECT AID` → `GET CHALLENGE (16B nonce)` илгээхэд утас `BiometricPrompt (Class 3)` баталгаажуулсны дараа `Ed25519(nonce || passport_id || timestamp)` гарын үсэг буцаана (replay боломжгүй).

## 3. Android Дотоод Архитектур (Security, Storage & Offline State Machine)

### 3.1. Техник Хангамжийн Түлхүүр ба Биометр (`Kotlin MethodChannel`)

* Android KeyStore нь `Ed25519`-ийг шууд signing-ээр бүх төхөөрөмжид дэмждэггүй тул хамгийн найдвартай хосолсон загвар ашиглана:

  1. Android StrongBox / TEE дотор `AES-256-GCM` мастер түлхүүр (`setUserAuthenticationRequired(true)`, `BIOMETRIC_STRONG`, `setInvalidatedByBiometricEnrollment(true)`).

  2. 32-байт `Ed25519` seed-ийг энэ мастер түлхүүрээр шифрлэж хадгална (`flutter_secure_storage ^11.2.0`, `AndroidOptions.biometric`).

  3. Гарын үсэг зурах бүрд хурууны хээ шаардаж, RAM дээр түр тайлж гарын үсэг зурмагц `zeroize` хийнэ.

* **Zero-Secret APK Policy:** APK дотор `KMS`, `DB`, `NFC_SDM_KEY` зэрэг ямар ч нууц түлхүүр орохгүй (`strings`/`apktool` CI шалгалттай).

### 3.2. Шифрлэгдсэн Локал Өгөгдлийн Сан (`SQLCipher` + `Drift`)

Бүх оффлайн өгөгдөл утас алдагдсан ч уншигдахгүй байхаар **256-бит SQLCipher** шифрлэлттэй SQLite дотор хадгалагдана:

| Локал Хүснэгт | Үндсэн баганууд | Зориулалт | 
| ----- | ----- | ----- | 
| `local_passport` | `passport_id`, `org_pubkey`, `role`, `contract_no`, `cert_cbor`, `synced_at` | 3D Паспорт дэлгэц болон оффлайн QR/HCE-д зориулсан баталгаат кэш | 
| `outbox_queue` | `idempotency_key (UUIDv7)`, `entity_id`, `parent_hash`, `event_type`, `payload_jcs`, `device_sig`, `state`, `retry_count`, `next_retry_at` | Оффлайн үйлдлийн FIFO дараалал (`PENDING` → `IN_FLIGHT` → `SYNCED` / `CONFLICT` / `DEAD_LETTER`) | 
| `gps_checkpoints` | `seq`, `lot_code`, `lat`, `lon`, `accuracy_m`, `speed_mps`, `recorded_at_utc`, `device_sig`, `synced` | Foreground service-ээс бичигдэх маршрутын цэгүүд | 
| `revocation_cache` | `passport_id`, `revoked_at`, `crl_version` | Сүлжээгүй үед хүчингүй болсон карт/ажилтныг таних локал жагсаалт | 

### 3.3. Оффлайн Синк State Machine (Zero Data Loss, Zero Silent Overwrite)

1. **Atomic Write:** Талбай дээр үйлдэл хийх бүрд `Drift` нэг SQLite транзакц дотор локал төлөв + `outbox_queue` бичлэгийг `RFC 8785 JCS` каноник JSON + `Ed25519` гарын үсэгтэйгээр хамт бичнэ.

2. **Exponential Backoff & Jitter:** `WorkManager` + `connectivity_plus` сүлжээ орсныг мэдрээд `1s → 2s → 4s → 8s → max 60s` интервалаар `POST /api/v1/mobile/sync/push` руу FIFO дарааллаар (нэг batch = 50 бичлэг) илгээнэ.

3. **Conflict Handling (`409 SYNC_CONFLICT`):** Сервер дээрх `curr_hash` нь утасны илгээсэн `parent_hash`-аас зөрвөл чимээгүй дарж устгахгүй (NO silent Last-Write-Wins!) — бичлэгийг `CONFLICT` төлөвт шилжүүлж, хэрэглэгч эсвэл админд зөрүүг харуулна.

### 3.4. Clean Mobile UI/UX (3 Дэлгэц · Zero Clutter)

Ар тал нь ийм хүнд, найдвартай ч **хэрэглэгчийн дэлгэц дээр илүүц шошго, урт техникийн нэрс огт харагдахгүй**:

1. **3D Паспорт Нүүр:** Гироскоп/хуруугаар эргэдэг цэвэрхэн 3D карт + доод хэсэгт **`NFC Уншуулах`** ба **`Нэвтрэх (Login)`** 2 том товч.

2. **Талбайн Бүртгэл:** Дүрдээ таарсан ганц гол үйлдэл (ачилт бүртгэх / GPS эхлүүлэх / карт шалгах).

3. **Синк & Нэвтрэлт:** 60 секундийн 3 оронтой кодоор батлах цонх + оффлайн дарааллын энгийн төлөв.

## 4. Private Local Backend Архитектур (Rust Axum + PostgreSQL 17)

### 4.1. Middleware & Хамгаалалтын Давхарга

1. **Transport:** Дотоод сүлжээнд TLS 1.3 (байгууллагын Private CA + Android `network_security_config.xml` cert pinning); USB хөгжүүлэлтэд `adb reverse tcp:8080 tcp:8080`.

2. **Auth Middleware:** `jsonwebtoken` (`Algorithm::EdDSA` хатуу түгжсэн, `HS256` хориотой), 15 минутын access token + rotation-тэй refresh token.

3. **Rate Limiting:** IP болон `passport_id` дээр Token-Bucket (`/nfc/verify` = 30 req/min, `/login/approve` = 10 req/min, `/sync/push` = 60 req/min).

### 4.2. PostgreSQL 17 Схем (6 Үндсэн Хүснэгт + Concurrency Lock)

* **`passports`**: `id UUID PK`, `org_id UUID`, `full_name TEXT`, `role TEXT`, `contract_no TEXT UNIQUE`, `nfc_uid BYTEA UNIQUE`, `nfc_last_ctr INT NOT NULL DEFAULT 0`, `device_pubkey BYTEA UNIQUE`, `status TEXT`, `created_at TIMESTAMPTZ`.

* **`nfc_keys`** *(Server-only encrypted)*: `passport_id UUID PK`, `k_sdm_enc BYTEA` (AES-256-GCM wrapped by `KMS_KEK_SECRET`), `key_version INT`.

* **`login_challenges`**: `jti UUID PK`, `target_client TEXT`, `match_code CHAR(3)`, `nonce BYTEA`, `expires_at TIMESTAMPTZ` (60s TTL), `consumed_at TIMESTAMPTZ`.

* **`lots_and_events`**: `id UUID PK`, `lot_code TEXT`, `curr_hash CHAR(64)`, `version INT`, `payload_jcs JSONB`, `device_sig BYTEA`, `idempotency_key UUID UNIQUE`, `recorded_at TIMESTAMPTZ`, `synced_at TIMESTAMPTZ`.

* **`sync_conflicts`**: `id UUID PK`, `lot_code TEXT`, `passport_id UUID`, `expected_parent_hash CHAR(64)`, `server_head_hash CHAR(64)`, `rejected_payload JSONB`, `resolved_at TIMESTAMPTZ`.

* **`audit_logs`** *(Strictly Append-Only)*: `chain_id TEXT`, `seq BIGINT`, `actor_passport_id UUID`, `event_type TEXT`, `prev_hash CHAR(64)`, `curr_hash CHAR(64)`, `PRIMARY KEY (chain_id, seq)`.

  * `REVOKE UPDATE, DELETE, TRUNCATE` + `BEFORE UPDATE OR DELETE OR TRUNCATE` blocking trigger + бичих бүрд `pg_advisory_xact_lock(hashtext(chain_id))` (Supavisor transaction pooling-д бүрэн аюулгүй).

### 4.3. Core Mobile API & WebSocket Протокол (8 Endpoint)

| Method & Path | Протокол / Хамгаалалт | Нарийн үйлдэл | 
| ----- | ----- | ----- | 
| `POST /api/v1/mobile/bind` | Invite Token + Ed25519 Proof-of-Possession | Утасны түлхүүр + NTAG 424 DNA чипний UID холбож гарын үсэгтэй COSE Паспорт олгоно | 
| `POST /api/v1/mobile/nfc/verify` | Bearer JWT + SUN (`uid`, `ctr`, `cmac`) | Атомик counter шалгалт (`ctr > nfc_last_ctr`) + AES-128 CMAC баталгаажуулалт | 
| `WS /api/v1/mobile/auth/stream` | Bearer JWT + 30s Heartbeat | Desktop/Web-ээс ирсэн 60 сек login хүсэлтийг утас руу бодит цагаар push хийнэ | 
| `POST /api/v1/mobile/auth/approve` | Bearer JWT + Ed25519 Sig over `jti || nonce` | 3 оронтой кодыг баталж нэг удаагийн session ticket гаргана (`409` if reused) | 
| `POST /api/v1/mobile/sync/push` | Bearer JWT + `Idempotency-Key` | Batch FIFO хадгалалт; `ed25519-dalek` `verify_strict()` + `parent_hash` шалгалт | 
| `GET /api/v1/mobile/sync/pull` | Bearer JWT + `?cursor=` | Delta шинэчлэлт + хүчингүй картын CRL жагсаалт татна | 
| `GET /api/v1/mobile/audit/verify` | `SECURITY_ADMIN` | Бүх `audit_logs` гинжний SHA-256 бүрэн бүтэн байдлыг шалгана | 
| `GET /api/v1/health` | Public (LAN) | DB + KMS + Clock-skew (`server_utc`) буцаана | 

## 5. Аюулгүй Байдлын Threat Model ба Failure Modes

| Халдлага / Алдааны эрсдэл | Хамгаалалтын механизм | 
| ----- | ----- | 
| **Биет NFC карт хуулбарлах** | NTAG 424 DNA 24-бит monotonic `SDMReadCtr` + серверийн AES-128 CMAC шалгалт (хуучин counter = шууд `422 CLONED_CHIP`). | 
| **Утас алдагдах / хулгайлагдах** | SQLCipher 256-бит DB шифрлэлт + StrongBox `BIOMETRIC_STRONG` түгжээ + сервер дээр 1 товчоор Паспорт цуцлах. | 
| **Оффлайн цаг ухраах (Clock Tampering)** | Утас сүлжээнд холбогдох бүрд `/health` `server_utc`-тай харьцуулж monotonic drift хадгална; `recorded_at` хэт зөрвөл `FLAGGED`. | 
| **MITM (Дотоод Wi-Fi дээр чагнах)** | TLS 1.3 + Android Certificate Pinning + бүх payload дээр End-to-End `Ed25519` гарын үсэг. | 
| **HyperOS (Redmi Note 12 Pro) Background Kill** | `FOREGROUND_SERVICE_LOCATION` notification + `WorkManager` expedited sync + Battery optimization exemption check. | 
| **Ирээдүйн Өргөтгөл (ZK & Cross-Org)** | `lots_and_events` хүснэгтээс Poseidon commitment гаргаж **Groth16 ZK-SNARK** болон **EVM/BNB Chain anchor** адаптерыг backend-ийг эвдэхгүйгээр залгана. | 

---

## 6. Бүрэн Хавтас ба Файлын Бүтэц (Production Monorepo Tree)

Доорх бүтэц нь зөвхөн **Android Mobile App** болон **Private Local Backend**-д зориулсан, илүүц веб/десктоп хоггүй цэвэрхэн монорепо загвар юм:

```text
mineraproof-mobile/
├── .env.example                                # Зөвхөн сервер дээрх нууц түлхүүрүүд (APK-д орохгүй)
├── .gitignore
├── Makefile                                    # setup, dev-backend, build-apk, adb-reverse, test-all
├── README.md
│
├── mobile/                                     # Android App (Flutter/Dart + Kotlin Native Channels)
│   ├── pubspec.yaml                            # drift, sqlcipher_flutter_libs, flutter_secure_storage, nfc_manager, mobile_scanner, geolocator, dio
│   ├── android/
│   │   └── app/src/main/
│   │       ├── AndroidManifest.xml             # NFC, HCE, FOREGROUND_SERVICE_LOCATION, USE_BIOMETRIC
│   │       ├── res/xml/
│   │       │   ├── apduservice.xml             # HCE AID registration (F04D494E45524101)
│   │       │   └── network_security_config.xml # Local LAN Private CA + Certificate Pinning
│   │       └── kotlin/mn/mineraproof/app/
│   │           ├── MainActivity.kt             # MethodChannel bridge (Biometric StrongBox + HCE)
│   │           ├── StrongBoxKeyManager.kt      # Hardware-backed AES-256-GCM master key (BIOMETRIC_STRONG)
│   │           └── PassportHceService.kt       # HostApduService (утас өөрөө ISO-DEP NFC карт болох)
│   ├── lib/
│   │   ├── main.dart                           # App bootstrap, SQLCipher init, WorkManager register
│   │   ├── core/
│   │   │   ├── config/
│   │   │   │   └── app_config.dart             # API_BASE_URL (default: http://127.0.0.1:8080, 0 secrets)
│   │   │   ├── crypto/
│   │   │   │   ├── ed25519_signer.dart         # Strict Ed25519 signing + RAM zeroize
│   │   │   │   ├── jcs_canonicalizer.dart      # RFC 8785 deterministic JSON canonicalizer
│   │   │   │   └── cose_verifier.dart          # Offline <200B COSE_Sign1 (alg=-19) & Base45 QR codec
│   │   │   ├── nfc/
│   │   │   │   ├── ntag424_reader.dart         # IsoDep NTAG 424 DNA NDEF/SUN parser (uid, ctr, cmac)
│   │   │   │   └── hce_channel.dart            # Dart ↔ PassportHceService.kt bridge
│   │   │   └── security/
│   │   │       ├── biometric_gate.dart         # Class 3 Fingerprint gate wrapper
│   │   │       └── clock_drift_guard.dart      # Offline clock-tampering detector (/health server_utc)
│   │   ├── data/
│   │   │   ├── local/
│   │   │   │   ├── app_database.dart           # Drift + SQLCipher 256-bit encrypted SQLite
│   │   │   │   ├── tables.dart                 # local_passport, outbox_queue, gps_checkpoints, revocation_cache
│   │   │   │   └── outbox_dao.dart             # Atomic transaction write + FIFO dequeue + conflict mark
│   │   │   ├── remote/
│   │   │   │   ├── api_client.dart             # Dio + TLS pinning + EdDSA JWT refresh + Idempotency-Key
│   │   │   │   └── auth_ws_client.dart         # WebSocket (/mobile/auth/stream) + 30s heartbeat
│   │   │   └── sync/
│   │   │       ├── sync_engine.dart            # Exponential backoff (1s→60s) + 409 CONFLICT state machine
│   │   │       └── gps_foreground_service.dart # 10s/25m signed GPS buffer (HyperOS battery safe)
│   │   ├── features/
│   │   │   ├── passport/
│   │   │   │   ├── passport_3d_screen.dart     # 3D tilt/flip Employee Card + NFC Tap + Login CTA
│   │   │   │   ├── passport_card_3d_widget.dart# Gyro/touch Matrix4 3D card renderer (front & back)
│   │   │   │   └── activation_screen.dart      # 1-time contract invite bind + keygen
│   │   │   ├── field_ops/
│   │   │   │   ├── field_work_screen.dart      # Role-adaptive 1-action screen (Lot / GPS / Verify)
│   │   │   │   └── qr_nfc_scanner_screen.dart  # CameraX QR + NFC dual scanner
│   │   │   └── auth_sync/
│   │   │       ├── login_approval_sheet.dart   # 60s countdown + 3-digit match code + fingerprint Sign
│   │   │       └── sync_queue_screen.dart      # Outbox inspection & 409 conflict resolver
│   │   └── shared/
│   │       ├── theme/app_theme.dart            # Dark OLED (#0B0F17), Copper (#F59E0B), 56-64dp thumb CTAs
│   │       └── widgets/sync_status_pill.dart   # Persistent top sync indicator
│   └── test/
│       ├── crypto_jcs_test.dart                # Cross-language RFC 8785 & COSE golden vectors
│       ├── outbox_sync_test.dart               # Offline FIFO + 409 conflict + retry tests
│       └── ntag424_parser_test.dart            # NXP AN12196 SUN vector parsing test
│
├── backend/                                    # Private Local Server (Single Rust Axum Workspace)
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── Dockerfile                              # rust:1-bookworm → debian:bookworm-slim + ca-certificates
│   ├── migrations/
│   │   ├── 0001_passports_and_nfc_keys.sql     # passports, nfc_keys (AES-GCM wrapped K_sdm)
│   │   ├── 0002_challenges_and_events.sql      # login_challenges, lots_and_events, sync_conflicts
│   │   └── 0003_immutable_audit_chain.sql      # audit_logs + REVOKE + blocking trigger + advisory lock
│   └── src/
│       ├── main.rs                             # Server boot, SQLx auto-migrate, TLS/HTTP bind
│       ├── config.rs                           # Fail-closed .env loader (KMS_KEK, Ed25519 JWT keys)
│       ├── middleware/
│       │   ├── auth_jwt.rs                     # Strict Algorithm::EdDSA verifier
│       │   └── rate_limit.rs                   # IP + passport_id token bucket
│       ├── crypto/
│       │   ├── ed25519.rs                      # ed25519-dalek verify_strict()
│       │   ├── ntag424_cmac.rs                 # AES-128-CMAC SUN verifier + atomic counter check
│       │   └── kms_envelope.rs                 # AES-256-GCM key wrapping for nfc_keys
│       ├── routes/
│       │   ├── mobile_bind.rs                  # POST /api/v1/mobile/bind
│       │   ├── mobile_nfc.rs                   # POST /api/v1/mobile/nfc/verify
│       │   ├── mobile_auth.rs                  # WS /auth/stream + POST /auth/approve
│       │   ├── mobile_sync.rs                  # POST /sync/push + GET /sync/pull
│       │   ├── admin_audit.rs                  # GET /audit/verify + passport revoke
│       │   └── health.rs                       # GET /api/v1/health (server_utc for clock-drift)
│       ├── audit/
│       │   └── hash_chain.rs                   # pg_advisory_xact_lock append-only SHA-256 chain
│       └── extensions/
│           └── zk_anchor_hook.rs               # Optional future Groth16 ZK / EVM anchor adapter
│
└── infra/
    ├── compose.yaml                            # postgres:17-alpine + mineraproof-mobile-api
    └── scripts/
        ├── gen_local_ca.sh                     # Private LAN TLS 1.3 cert + Android pin generator
        └── adb_dev.sh                          # adb reverse tcp:8080 tcp:8080 + scrcpy launcher
```
