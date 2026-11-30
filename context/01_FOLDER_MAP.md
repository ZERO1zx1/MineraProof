# 01 · Complete Folder Map — MineraProof v6.0 (54 Zero-Code Markdown Files)

- `README.md` — Master project index (v6.0)
- `context/` (7 files): `00_MASTER_CONTEXT.md`, `01_FOLDER_MAP.md`, `02_UX_AND_ROLES_CONTEXT.md`, `03_SECURITY_RULES.md`, `04_HACKATHON_CONTEXT.md`, `05_MARKET_AND_REGULATORY_RESEARCH_2026.md`, `06_COMPETITOR_AND_PILOT_CONTEXT.md`
- `architecture/` (8 files): `01_SYSTEM_ARCHITECTURE.md` through `08_PHYSICAL_NFC_QR_TAG_AND_DRIVER_GPS.md`
- `backend/` (9 decoupled modules): `api-gateway`, `trust-core`, `chain-anchor`, `database`, `sync-service`, `doc-parser`, `messenger-service`, `audit-service`, `ai-assistant`
- `frontend/` (6 Next.js folders): `app`, `components`, `features`, `hooks`, `lib`, `types`
- `desktop/` (1 folder): `src-tauri` (Tauri v2 + Stronghold + QR/NFC challenge login)
- `mobile/` (6 Flutter/Dart folders): `android`, `lib/core`, `lib/features`, `lib/models`, `lib/screens`, `lib/services`
- `shared/` (4 schemas): `epcis`, `geo`, `oecd`, `passport` (complete Passport Core Specification)
- `fixtures/` (4 deterministic demo sets): `geojson-gobi`, `lot-cu01-happy`, `lot-cu01-rev1-conflict`, `lot-cu01-voided-tampered`
- `hackathon/` (6 files): `01_stage1_submission_1130.md` through `06_JUDGES_QA_AND_DEMO_RUNBOOK.md`
- `infra/` & `tests/` (2 files): Single-backend hosting, server-side `.env` (Resend, SendSMS.mn, Gemini, DB, Chain), `adb reverse` local demo, and E2E test specs

## Added in v7.0 (55 Total Zero-Code Markdown Files)
- `architecture/09_DEEP_CRYPTO_AND_ANCHOR_INVARIANTS.md` — Cross-language RFC 8785 JCS, AES-256-GCM envelope rotation, BSC/opBNB anchoring & 5 FSM invariants
- Deeply upgraded Pool 1–10 specs in `context/05`, `shared/passport`, `architecture/02`, `architecture/06`, `frontend/src/components`, `desktop/src-tauri`, `mobile/android`, `infra`, and `tests`.
