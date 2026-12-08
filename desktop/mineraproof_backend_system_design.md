# MineraProof — Senior-Level Private Local Backend System Design & Engineering Context (Rust Axum + PostgreSQL 17 · Zero-Code Spec)

**Хамрах хүрээ:** Байгууллагын өөрийн дотоод серверт (Private LAN / On-Premises) дангаараа ажиллах **MineraProof Backend** (`Rust` · `Axum` · `SQLx` · `PostgreSQL 17`). Android Mobile 3D Паспорт, Tauri v2 Desktop апп болон Web порталын бүх баталгаажуулалт, физик NFC чипний криптограф, оффлайн синк, 1-байт PDF бүрэн бүтэн байдал, болон өөрчлөгдөшгүй аудит гинжний цорын ганц итгэмжлэгдсэн төв (Single Source of Truth).

---

## 1. Системийн Архитектур ба Итгэлцлийн Хил (Trust Boundaries)

```text
┌──────────────────────┐  ┌──────────────────────┐  ┌──────────────────────┐
│ Android 3D Passport  │  │ Desktop (Tauri v2)   │  │ Org Web Portal       │
│ • SQLCipher Outbox   │  │ • USB PC/SC NFC      │  │ • Role Views         │
│ • StrongBox Ed25519  │  │ • Native PDF SHA-256 │  │ • Public Verify      │
└──────────┬───────────┘  └──────────┬───────────┘  └──────────┬───────────┘
           └─────────────────────────┼─────────────────────────┘
                                     │ Private LAN TLS 1.3 (or 127.0.0.1 local dev)
                                     ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  MINERAPROOF PRIVATE LOCAL BACKEND (Single Rust Axum Binary)               │
│  ┌──────────────────────────────────────────────────────────────────────┐  │
│  │ Edge & Security Middleware                                           │  │
│  │ • TLS 1.3 (rustls) · Token-Bucket Rate Limit · Strict EdDSA JWT      │  │
│  │ • Request-ID / Structured Tracing · Fail-Closed Config & KMS Loader  │  │
│  └──────────────────────────────────┬───────────────────────────────────┘  │
│  ┌───────────────────┐ ┌────────────┴──────────┐ ┌──────────────────────┐  │
│  │ Identity & Auth   │ │ Core Domain & Sync    │ │ Integrity & Audit    │  │
│  │ • NTAG 424 CMAC   │ │ • Lots & Revisions    │ │ • 1-Byte PDF Guard   │  │
│  │ • 60s QR Broker   │ │ • Idempotent Outbox   │ │ • Append-Only Chain  │  │
│  │ • Session Revoke  │ │ • 409 Conflict Engine │ │ • Advisory Lock Seq  │  │
│  └─────────┬─────────┘ └───────────┬───────────┘ └──────────┬───────────┘  │
│            └───────────────────────┼────────────────────────┘              │
│                                    ▼                                       │
│             [ PostgreSQL 17 (ACID · Row Locks · Immutable Triggers) ]      │
│                                    │                                       │
│             [ Optional Future Hook: Groth16 ZK-SNARK / EVM Anchor ]        │
└────────────────────────────────────────────────────────────────────────────┘
```

### 5 Хатуу Backend Дүрэм
1. **Zero Public Cloud Dependency:** Дотоод сүлжээ тасарсан ч компани дотор 100% бие даан ажиллана (гаднын SaaS Auth, гуравдагч KMS шаардахгүй).
2. **Fail-Closed Startup:** `DATABASE_URL`, `KMS_KEK_SECRET` (32B), `JWT_ED25519_PRIVATE_KEY` дутуу эсвэл сул байвал сервер огт асахгүй, шууд алдаатай зогсоно.
3. **Strict Cryptographic Verification:** `ed25519-dalek` дээр зөвхөн `verify_strict()` ашиглана (malleability хамгаалалт); JWT дээр `Algorithm::EdDSA` хатуу түгжиж `HS256`/`none` алгоритмыг бүрэн хориглоно.
4. **Zero Silent Overwrite:** Оффлайн синк ирэхэд серверийн `curr_hash` зөрвөл чимээгүй дарахгүй — заавал `409 SYNC_CONFLICT` буцааж `sync_conflicts` хүснэгтэд бүртгэнэ.
5. **Irreversible Voiding & Append-Only Audit:** `VOIDED` болсон багц эсвэл хуучин `Rev.1` хэзээ ч дахин `ACTIVE` болохгүй; `audit_logs` дээр `UPDATE/DELETE/TRUNCATE` DB түвшинд хаалттай.

---

## 2. Өгөгдлийн Сангийн Схем (PostgreSQL 17 · 9 Үндсэн Хүснэгт)

| Хүснэгт | Гол баганууд ба Индексүүд | Инженерчлэлийн Хамгаалалт |
| :--- | :--- | :--- |
| **`organizations`** | `id UUID PK`, `name TEXT`, `org_pubkey BYTEA`, `private_ca_fp TEXT`, `created_at TIMESTAMPTZ` | Оффлайн COSE гэрчилгээ шалгах байгууллагын үндсэн нийтийн түлхүүр |
| **`passports`** | `id UUID PK`, `org_id UUID FK`, `full_name TEXT`, `role TEXT`, `contract_no TEXT UNIQUE`, `nfc_uid BYTEA UNIQUE`, `nfc_last_ctr INT DEFAULT 0`, `device_pubkey BYTEA UNIQUE`, `status TEXT` (`ACTIVE`/`REVOKED`), `updated_at TIMESTAMPTZ` | Ажилтны гэрээт Паспорт; `nfc_last_ctr` зөвхөн атомик өсөх нөхцөлөөр шинэчлэгдэнэ |
| **`nfc_keys`** | `passport_id UUID PK FK`, `k_sdm_enc BYTEA`, `nonce BYTEA`, `key_version INT` | Зөвхөн серверт хадгалагдах NTAG 424 DNA `K_sdm` түлхүүр (AES-256-GCM wrapped) |
| **`sessions`** | `id UUID PK`, `passport_id UUID FK`, `client_type TEXT` (`DESKTOP`/`MOBILE`/`WEB`), `device_label TEXT`, `refresh_hash BYTEA UNIQUE`, `expires_at TIMESTAMPTZ`, `revoked_at TIMESTAMPTZ` | Profile дээр харагдах Active Devices & 1-товч Session Revocation + Refresh Rotation |
| **`login_challenges`** | `jti UUID PK`, `target_client TEXT`, `desktop_fp TEXT`, `match_code CHAR(3)`, `nonce BYTEA`, `state TEXT` (`PENDING`/`APPROVED`/`CONSUMED`/`EXPIRED`/`DENIED`), `ticket_hash BYTEA`, `expires_at TIMESTAMPTZ` | 60 секундийн Anti-Quishing login FSM; нэг удаагийн `ticket` хэрэглэгдмэгц устана |
| **`lots`** | `id UUID PK`, `lot_code TEXT UNIQUE`, `effective_revision INT`, `status TEXT` (`DRAFT`/`ACTIVE`/`HOLD`/`APPROVED`/`BLOCKED`/`VOIDED`), `curr_hash CHAR(64)`, `net_wmt NUMERIC(12,3)`, `truck_plate TEXT`, `updated_at TIMESTAMPTZ` | Экспортын багцын одоогийн төлөв + optimistic concurrency `curr_hash` |
| **`lot_revisions`** | `id UUID PK`, `lot_id UUID FK`, `rev_no INT`, `pdf_sha256 CHAR(64)`, `pdf_bytes BIGINT`, `eof_clean BOOLEAN`, `payload_jcs JSONB`, `signer_passport_id UUID`, `device_sig BYTEA`, `idempotency_key UUID UNIQUE`, `UNIQUE(lot_id, rev_no)` | `Rev.0 → Rev.1 → Rev.2` хувилбарын бүрэн түүх; PDF 1-байт шалгалтын эх сурвалж |
| **`sync_conflicts`** | `id UUID PK`, `lot_code TEXT`, `passport_id UUID`, `expected_parent_hash CHAR(64)`, `server_head_hash CHAR(64)`, `rejected_payload JSONB`, `resolution TEXT`, `resolved_at TIMESTAMPTZ` | Оффлайн зөрчлийн бүртгэл (`409 SYNC_CONFLICT`) — Desktop/Mobile дээр 2 баганат Diff-ээр шийднэ |
| **`audit_logs`** | `chain_id TEXT`, `seq BIGINT`, `actor_passport_id UUID`, `actor_role TEXT`, `event_type TEXT`, `entity_ref TEXT`, `payload_hash CHAR(64)`, `prev_hash CHAR(64)`, `curr_hash CHAR(64)`, `created_at TIMESTAMPTZ`, `PRIMARY KEY (chain_id, seq)` | `REVOKE UPDATE, DELETE, TRUNCATE` + blocking trigger + `pg_advisory_xact_lock(hashtext(chain_id))` |

---

## 3. Криптограф ба Гол Протоколын Гэрээ

### 3.1. NXP NTAG 424 DNA SUN / AES-128-CMAC Баталгаажуулалт
- **Оролт:** `uid (7B)` + `ctr (3B)` + `cmac (8B)` (Mobile NFC эсвэл Desktop USB PC/SC уншигчаас ирнэ) ([NXP AN12196](https://www.nxp.com/docs/en/application-note/AN12196.pdf)).
- **Атомик Anti-Cloning:** Сервер `nfc_keys`-ээс `K_sdm`-ийг `KMS_KEK_SECRET`-ээр RAM дээр түр тайлж (`zeroize` хамгаалалттай) AES-128-CMAC тулгаад:
  - `UPDATE passports SET nfc_last_ctr = $ctr WHERE nfc_uid = $uid AND nfc_last_ctr < $ctr AND status = 'ACTIVE'`
  - Хэрэв мөр шинэчлэгдэхгүй бол (хуучин/ижил counter) → **`422 CLONED_CHIP_DETECTED`** буцааж `audit_logs`-т шууд анхааруулга бичнэ.

### 3.2. 60 Секундийн Anti-Quishing Remote Login Broker
1. Desktop/Web `WS /api/v1/auth/remote-ws` нээхэд сервер `login_challenges` бичлэг (`jti`, санамсаргүй 3 оронтой `match_code`, 16B `nonce`, `TTL = 60s`) үүсгэж QR payload буцаана.
2. Ажилтан Mobile 3D Паспорт дээр `482` таарч байгааг баталж `Ed25519(jti || nonce || match_code)` гарын үсэг илгээхэд сервер гарын үсгийг шалгаад `state = APPROVED` болгож, нэг удаагийн `ticket`-ийг WebSocket-оор Desktop руу түлхэнэ.
3. Desktop `POST /api/v1/auth/remote-login`-оор `ticket`-ийг `Access JWT (15m)` + `Refresh Token` болгон солино (`sessions` хүснэгтэд бүртгэгдэнэ).

### 3.3. Оффлайн Синк & Зөрчил Шийдэх Хөдөлгүүр (`POST /api/v1/sync/push`)
- Batch хэмжээ: дээд тал нь **50 бичлэг/хүсэлт** (FIFO дарааллаар).
- Бичлэг бүрд дараалан шалгана:
  1. `idempotency_key` (UUIDv7) давхцвал өмнөх хариуг буцаана (duplicate-safe).
  2. `payload_jcs` дээр `ed25519-dalek::verify_strict()` шалгана.
  3. `recorded_at` нь серверийн цагаас хэт зөрвөл (`±5 мин`-аас дээш) `CLOCK_SKEW_FLAGGED` тэмдэглэгээ тавина.
  4. `parent_hash != lots.curr_hash` бол **`409 SYNC_CONFLICT`** буцааж `sync_conflicts` хүснэгтэд хадгална.

### 3.4. 1-Байт PDF Бүрэн Бүтэн Байдал ба Shadow-Attack Хамгаалалт
- PDF бүртгэх/шалгах үед сервер raw байт урсгал дээр `%PDF-` header, сүүлчийн `%%EOF` маркер (ард нь нууцлагдсан нэмэлт байт байхгүй), `ByteRange` бүрэн бүтэн байдал, болон `SHA-256` хэшийг тооцож `lot_revisions`-т хадгална.
- `VOIDED` төлөвт шилжсэн багц дээр Export Gate `APPROVE` дуудагдвал DB constraint болон handler түвшинд **`409 LOT_VOIDED_IRREVERSIBLE`** буцаана.

---

## 4. Бүрэн API & WebSocket Гадаргуу (RBAC & Rate Limit)

| Бүлэг | Method & Path | Эрх (RBAC) & Rate Limit | Үүрэг |
| :--- | :--- | :--- | :--- |
| **Auth & Sessions** | `WS /api/v1/auth/remote-ws` | Public LAN · 20/min | Desktop/Web 60 сек QR challenge & SSE fallback |
| | `POST /api/v1/auth/remote-login` | One-Time Ticket · 10/min | Ticket → EdDSA Access JWT + Refresh Token |
| | `POST /api/v1/auth/nfc-login` | USB PC/SC APDU · 20/min | Desktop USB NFC уншигчаар шууд нэвтрэх |
| | `POST /api/v1/auth/refresh` | Refresh Token · 30/min | Refresh rotation (хуучин токен дахин хэрэглэвэл бүх сесс цуцална) |
| | `GET /api/v1/sessions` | Authenticated | Profile дээр харагдах Active Devices жагсаалт |
| | `DELETE /api/v1/sessions/:id` | Authenticated | Тодорхой төхөөрөмжийн сессийг зайнаас цуцлах |
| **Mobile Passport** | `POST /api/v1/mobile/bind` | Invite Token · 5/min | Утасны Ed25519 түлхүүр + NTAG 424 UID холбож COSE Паспорт олгох |
| | `POST /api/v1/mobile/nfc/verify` | Authenticated · 30/min | Биет NTAG 424 DNA CMAC + monotonic counter шалгах |
| | `WS /api/v1/mobile/auth/stream` | Authenticated (Mobile) | Desktop/Web login хүсэлтийг утас руу push хийх |
| | `POST /api/v1/mobile/auth/approve` | Authenticated (Mobile) · 10/min | 3 оронтой код + Ed25519 гарын үсгээр нэвтрэлт батлах |
| **Offline Sync** | `POST /api/v1/sync/push` | Authenticated · 60/min | Mobile/Desktop SQLite outbox FIFO batch sync (`409` conflict илрүүлнэ) |
| | `GET /api/v1/sync/pull` | Authenticated · 60/min | Cursor-based delta + хүчингүй картын CRL жагсаалт |
| | `POST /api/v1/sync/conflicts/:id/resolve` | `LAB_AUDITOR` / `ADMIN` | 2 баганат Diff-ээр зөрчлийг баталж шийдвэрлэх |
| **Lots & PDF** | `GET /api/v1/lots` | Authenticated | Шүүлтүүртэй багцын жагсаалт + идэвхтэй хувилбар |
| | `GET /api/v1/lots/:code/revisions` | Authenticated | `Rev.0 → Rev.N` хувилбарын бүрэн түүх |
| | `POST /api/v1/lots/:code/revisions` | `LAB_AUDITOR` / `WEIGHBRIDGE` | Шинэ Ed25519-аар гарын үсэг зурсан хувилбар (`Rev.1 → Rev.2`) + PDF SHA-256 бүртгэх |
| | `POST /api/v1/lots/:code/revisions/portal` | `WEB` + `LAB_AUDITOR` / `WEIGHBRIDGE` | Вэб порталын server-attested PDF бүртгэл (хөтөч device түлхүүр хадгалахгүй) |
| | `POST /api/v1/verify/pdf-hash` | Public LAN · 30/min | Local Rust-аас ирсэн SHA-256-г `VERIFIED`/`SUPERSEDED`/`TAMPERED`/`VOIDED` тулгах |
| | `POST /api/v1/lots/:code/export-decision` | `CUSTOMS_BUYER` | `APPROVE` / `HOLD` / `BLOCK` (`VOIDED` дээр `APPROVE` хаалттай) |
| **Audit & Ops** | `GET /api/v1/audit/verify` · `GET /api/v1/audit/logs` · `GET /api/v1/health` | `SECURITY_ADMIN` / LAN | SHA-256 аудит гинж бүрэн шалгах · append-only лог унших · DB/KMS/Clock-skew (`server_utc`) |

---

## 5. Аюулгүй Байдал, Ажиглалт (Observability) ба Сэргээлт

- **Private LAN TLS 1.3:** `rustls` дээр байгууллагын дотоод CA сертификат ашиглаж, Mobile/Desktop клиентэд SHA-256 pin хийнэ (локал хөгжүүлэлтэд `APP_ENV=local` дээр HTTP `127.0.0.1:8080` зөвшөөрнө).
- **Observability:** `tracing` + `tracing-subscriber` бүтэцлэгдсэн JSON лог (`request_id`, `passport_id`, `latency_ms` — нууц түлхүүр, JWT хэзээ ч логдохгүй) + Prometheus `/metrics` (зөвхөн `127.0.0.1` дээр нээлттэй).
- **Нөөцлөлт (Backup & Recovery):** Шөнө бүрийн шифрлэгдсэн `pg_dump` (LAN NAS руу) + PostgreSQL WAL archiving; сэргээсний дараа `GET /api/v1/audit/verify` автоматаар гүйж гинж тасраагүйг батална.
- **Ирээдүйн Өргөтгөл (Optional Plugin Trait):** `AnchorHook` Rust trait-ээр дамжуулан `lots`/`lot_revisions`-ийн хэшийг **Groth16 ZK-SNARK** эсвэл **EVM/BNB Chain** руу үндсэн backend-ийг эвдэхгүйгээр холбоно.

---

## 6. SDK, Rust Crate Stack & Deployment Toolchain

| Давхарга | Crate / SDK / Хэрэгсэл | Хувилбар ба Зориулалт |
| :--- | :--- | :--- |
| **Language & Runtime** | Rust `1.85+` stable (`cargo`, `rustup`), `tokio` (`full`) | Async multi-threaded runtime, zero-GC, санах ойн аюулгүй байдал |
| **Web & WebSocket** | `axum` `0.8`, `tower`, `tower-http`, `tower-governor`, `rustls` | HTTP/WS router, CORS/Trace middleware, IP+User rate limit, TLS 1.3 |
| **Database & Migrations** | `sqlx` `0.8` (`postgres`, `runtime-tokio`, `migrate`, `uuid`, `chrono`), **PostgreSQL 17** | Compile-time шалгалттай SQL, ACID транзакц, advisory lock |
| **Cryptography** | `ed25519-dalek` (`verify_strict`), `aes-gcm`, `cmac`, `aes`, `sha2`, `jsonwebtoken` (`EdDSA`), `coset` (COSE), `zeroize` | NTAG 424 CMAC, KMS envelope, EdDSA JWT, COSE Паспорт, RAM арчилт |
| **Serialization & IDs** | `serde`, `serde_json`, `serde_jcs` (RFC 8785), `uuid` (`v7`), `time` / `chrono` | Детерминистик каноник JSON, цагийн дараалалтай UUIDv7 |
| **Observability** | `tracing`, `tracing-subscriber` (`json`), `metrics-exporter-prometheus` | Бүтэцлэгдсэн аудит/системийн лог, LAN мониторинг |
| **Container & Runtime** | Docker / Podman Compose, `rust:1-bookworm` builder → `debian:bookworm-slim` + `ca-certificates`, `postgres:17-alpine` | Өөрийн серверт 1 командаар асах, гадаад хамааралгүй дүрс |

---

## 7. Бүрэн Хавтас ба Файлын Бүтэц (`backend/` · ~3,500–4,500 мөр)

```text
backend/
├── Cargo.toml                                  # axum, tokio, sqlx, ed25519-dalek, aes-gcm, cmac, sha2, jsonwebtoken, tower-governor, rustls, zeroize
├── Cargo.lock
├── Dockerfile                                  # Multi-stage: rust:1-bookworm → debian:bookworm-slim + ca-certificates
├── .env.example                                # DATABASE_URL, KMS_KEK_SECRET, JWT_ED25519_PRIVATE_KEY, APP_ENV, TLS_CERT_PATH
│
├── migrations/                                 # PostgreSQL 17 versioned SQL migrations
│   ├── 0001_orgs_passports_nfc_keys.sql        # organizations, passports, nfc_keys (AES-256-GCM wrapped)
│   ├── 0002_sessions_and_challenges.sql        # sessions (active devices), login_challenges (60s TTL)
│   ├── 0003_lots_revisions_conflicts.sql       # lots, lot_revisions, sync_conflicts + VOIDED guard
│   └── 0004_immutable_audit_chain.sql          # audit_logs + REVOKE + blocking trigger + advisory lock helper
│
├── src/
│   ├── main.rs                                 # Fail-closed boot, SQLx auto-migrate, TLS 1.3 / HTTP bind, graceful shutdown
│   ├── config.rs                               # Strict env validation (zero fallback secrets in prod)
│   ├── state.rs                                # Shared AppState (PgPool, KMS handle, WS challenge hub, AnchorHook)
│   ├── error.rs                                # Typed AppError → clean JSON error codes (409 SYNC_CONFLICT, 422 CLONED_CHIP)
│   │
│   ├── middleware/
│   │   ├── auth_jwt.rs                         # Strict Algorithm::EdDSA verifier + active session check
│   │   ├── rbac.rs                             # Role guard extractors (LAB_AUDITOR, CUSTOMS_BUYER, SECURITY_ADMIN)
│   │   ├── rate_limit.rs                       # IP + passport_id token bucket (tower-governor)
│   │   └── request_trace.rs                    # Request-ID & structured tracing spans
│   │
│   ├── crypto/
│   │   ├── ed25519.rs                          # ed25519-dalek verify_strict() + RFC 8785 JCS verifier
│   │   ├── ntag424_cmac.rs                     # NXP AN12196 AES-128-CMAC SUN verifier + atomic counter check
│   │   ├── kms_envelope.rs                     # AES-256-GCM key wrap/unwrap for nfc_keys + zeroize
│   │   ├── cose_passport.rs                    # <200B COSE_Sign1 (alg=-19) offline passport generator
│   │   └── pdf_guard.rs                        # %PDF- / %%EOF / ByteRange shadow-attack & SHA-256 verifier
│   │
│   ├── services/
│   │   ├── auth_broker.rs                      # 60s QR Challenge FSM + WebSocket broadcast hub + ticket exchange
│   │   ├── session_service.rs                  # Active device registry, refresh rotation & remote revoke
│   │   ├── sync_engine.rs                      # Batch FIFO outbox processor, idempotency, 409 conflict recorder
│   │   ├── lot_service.rs                      # Revision state machine (Rev.0→Rev.2, irreversible VOIDED)
│   │   └── audit_chain.rs                      # pg_advisory_xact_lock append-only SHA-256 writer & full verifier
│   │
│   ├── routes/
│   │   ├── mod.rs                              # Router assembly + middleware layers
│   │   ├── auth.rs                             # /remote-ws, /remote-login, /nfc-login, /refresh, /sessions
│   │   ├── mobile.rs                           # /mobile/bind, /mobile/nfc/verify, /mobile/auth/stream, /approve
│   │   ├── sync.rs                             # /sync/push, /sync/pull, /sync/conflicts/:id/resolve
│   │   ├── lots.rs                             # /lots, /lots/:code/revisions(/portal), /verify/pdf-hash, /export-decision, /void
│   │   └── ops.rs                              # /audit/verify, /audit/logs, /health (server_utc), /metrics
│   │
│   └── extensions/
│       └── anchor_hook.rs                      # Optional future Groth16 ZK-SNARK / EVM hash anchor trait
│
└── tests/
    ├── ntag424_replay_test.rs                  # Counter replay → 422 CLONED_CHIP_DETECTED integration test
    ├── sync_conflict_test.rs                   # Idempotency + parent_hash mismatch → 409 SYNC_CONFLICT test
    ├── audit_immutability_test.rs              # Verify UPDATE/DELETE fails at DB level + hash chain intact
    └── pdf_void_guard_test.rs                  # 1-byte tamper & VOIDED export block verification
```
