# 01 · Системийн ерөнхий архитектур ба Холболтын Зураглал (MineraProof v8.0)

## 1. Нэгдсэн Single-Backend Hosting + 3 Клиент
Бүх бизнесийн логик, сервер `.env` нууц түлхүүрүүд (`RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `SENDSMS_MN_TOKEN`, `GEMINI_API_KEY`, `SUPABASE_SECRET_KEY`, `KMS_KEK_SECRET`, `CHAIN_ANCHOR_PRIVATE_KEY`), OTP илгээлт болон AI дуудалт **нэг л Backend API + DB** (үүлэн: Vercel + Supabase; эсвэл локал: Arch Linux + Nginx) дээр төвлөрнө. 3 клиент бүгд зөвхөн `API_BASE_URL` + хэрэглэгчийн JWT-ээр холбогдоно:

1. **Талбай ба Тээвэр (`mobile/` — Flutter/Dart Android APK, Redmi Note 12 Pro API 34):**
   - `MINE_OPERATOR` & `DRIVER` дүрүүдэд зориулсан 56–64dp бээлийтэй дарах, нарны гэрэлд уншигдах UI.
   - Батерейгүй пассив **NTAG 424 DNA NFC + лазер `<200B` Base45 QR** (COSE `alg=-19`) уншуулах, онлайн үед live GPS дамжуулах (сүлжээ тасарвал `drift` SQLite буферт хадгалах), Keystore-оор хамгаалсан Ed25519 seed ашиглаж гарын үсэг зурах (энгийн үйлдэлд Strong Biometric, tracking session эхлэхэд нэг баталгаажуулалт), мөн Desktop-ийн 60s QR/NFC нэвтрэлтийг батлах.
2. **Оффис / Пүү (`desktop/` — Tauri v2 + Stronghold + SQLite):**
   - `frontend/desktop`-ийн Tauri asset build-ийг `@tauri-apps/plugin-http` (CORS-гүй Rust HTTP), `tauri-plugin-sql` (atomic SQLite transactions), `tauri-plugin-stronghold` дээр ажиллуулна.
   - 4 шаттай жинлүүрийн CSV импорт (`File → Map → Validate → Submit`), 5 төлөвт Offline Sync Bar, дундын PC дээр нууц үггүй 60s QR/NFC нэвтрэлт.
3. **Портал & Public Passport (`frontend/` — Next.js App Router on Vercel):**
   - 6 дүрийн вэб самбар, нэвтрэлтгүй Public Passport (жолоочийн PII ба үнийг нууна), WebCrypto Worker 1-байт PDF шалгагч (`VERIFIED / SUPERSEDED / TAMPERED / VOID`; танигдаагүй багц/баримтыг тусад нь харуулна), vanilla MapLibre GL JS v6 Өмнөговийн зураг, Export Decision Gate.

## 2. Задарсан 9 Модульт Backend (`backend/`)
- `trust-core` (Rust: JCS, Ed25519 `verify_strict`, AES-256-GCM, FSM)
- `api-gateway` (Rust Axum: REST/WS, 6-role RBAC, Argon2 `spawn_blocking`, Resend/SendSMS.mn OTP)
- `database` (Supabase PG: append-only `audit_logs` trigger + `pg_advisory_xact_lock`, 6-role RLS, `bootstrap_first_admin`)
- `sync-service` (Rust: SQLite outbox push/pull, idempotency, `parent_hash` → `409 SYNC_CONFLICT`)
- `audit-service` (Rust: 7-column hash chain + Audit Bundle export)
- `messenger-service` (Rust: lot-scoped chat + Resend/SendSMS.mn escalation; Realtime subscription хийгдээгүй)
- `doc-parser` (Python FastAPI: `%PDF-` & `%%EOF` shadow check, CSV validator, EPCIS 2.0 mapper)
- `chain-anchor` (Rust `alloy` + Solidity OZ v5 `AccessControlDefaultAdminRules` + `LOG4` event anchor)
- `ai-assistant` (Gemini `3.5-flash-lite` PDF extraction + `4-hydrogen` File Search RAG + `decision-1`, 0 GPU, 0 signing keys)
