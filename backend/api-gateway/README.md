# `backend/api-gateway/` — REST/WebSocket API Contracts, RBAC & Security

The executable route table is defined in `src/lib.rs`; this document summarizes the security contract and should be read with the implementation. Production mode requires PostgreSQL, EdDSA JWT keys, KMS, OTP pepper, Turnstile, and the server-side `.env`.

## 1. Axum 0.8.9 Middleware Stack (Execution Order)
1. `TraceLayer` (structured JSON request/latency logging, strips `Authorization` & OTP bodies).
2. `CorsLayer` — Explicit origin allowlist for Next.js Web (`https://mineraproof.vercel.app`, `http://localhost:3000`). **NEVER** `*` with `Authorization`. Tauri uses `@tauri-apps/plugin-http` (Rust-side); Flutter uses native HTTP.
3. `RateLimitLayer` — IP + route bucket: `/auth/request-otp` = `1 req/IP/min` + `1 req/phone/60s` + `5/hr/phone`; `/auth/login` = `10 req/IP/5min`; general API = `120 req/min`.
4. `AuthMiddleware` (`axum::middleware::from_fn_with_state`) — Validates `Authorization: Bearer <jwt>` using `jsonwebtoken 11.1.0` pinned strictly to `Algorithm::EdDSA` (`validate_exp = true`, `validate_nbf = true`, explicit `iss` & `aud`), injecting `AuthContext { user_id, role, org_id }`.
5. `RoleGuardExtractor` — Typed Axum `FromRequestParts` rejecting unauthorized roles with `403 FORBIDDEN` before handler execution.

## 2. Complete Endpoint Contract Table
| Method & Path | Allowed Roles | Request Payload / Headers | Success Response | Error Codes |
| :--- | :--- | :--- | :--- | :--- |
| `POST /api/v1/auth/bootstrap` | Public (1-time) | `{ bootstrap_token, email, phone_e164, password, full_name }` | `201 { user_id, role: "SECURITY_ADMIN" }` | `401`, `403 ALREADY_BOOTSTRAPPED` |
| `POST /api/v1/auth/login` | Public | `{ identifier (email or +976...), password }` (Argon2id in `spawn_blocking` + `Semaphore`) | `200 { access_token, refresh_token, user_id, role, org_id }` | `401`, `429` |
| `POST /api/v1/auth/request-otp` | Public + Turnstile | `{ channel: "RESEND_EMAIL"|"SENDSMS_MN", target, turnstile_token }` | `202 { challenge_id, expires_in_sec: 300 }` | `400 INVALID_MN_PHONE`, `429` |
| `POST /api/v1/auth/verify-otp` | Public | `{ challenge_id, code_6digit }` | `200 { access_token, refresh_token, role }` | `401 INVALID_OTP`, `423 LOCKED_3_ATTEMPTS` |
| `POST /api/v1/auth/refresh` / `POST /api/v1/auth/logout` | Public with refresh token | Rotating refresh token / family revocation | `200` | `401 INVALID_REFRESH_TOKEN`, `REFRESH_TOKEN_REUSE_DETECTED` |
| `WS /api/v1/auth/remote-ws` | Desktop Ephemeral | Frames: `init{pubkey}` → `nonce_proof` → `heartbeat` (30s) | Server pushes: `hello{timeout_ms:60000}`, `pending_remote_init{fingerprint,match_code}`, `pending_ticket`, `pending_login{ticket}` | Close `4003` timeout |
| `POST /api/v1/auth/remote-finish` | Mobile Auth | `{ handshake_token, fingerprint, device_id, timestamp, ed25519_sig }` | `200 { status: "APPROVED" }` | `401`, `409 CHALLENGE_REUSED` |
| `POST /api/v1/auth/remote-login` | Desktop Ephemeral | `{ ticket, fingerprint }` | `200 { encrypted_session_bundle }` | `401`, `409` |
| `POST /api/v1/lots` | `MINE_OPERATOR` | `Idempotency-Key` + `{ lot_code, mv_license, net_weight_t, seal_uid_ntag424, jcs_payload, mine_sig }` | `201 { lot_id, rev: 0, curr_hash }` | `400`, `409 DUPLICATE` |
| `GET /api/v1/lots/:id` | All 6 Roles | `Authorization: Bearer` | Role-projected DTO (`DRIVER` omits `commercial_price_enc`) | `403`, `404` |
| `POST /api/v1/lots/:id/contract` | `MINE_OPERATOR` | `{ contract_ref_code, buyer_org_id, terms_enc, terms_jcs_sha256, milestones[], party_sig }` | `201 { contract_id, status: "DRAFT", milestones_created }` | `403`, `409 CONTRACT_EXISTS` |
| `POST /api/v1/lots/:id/contract/buyer-sign` | `CUSTOMS_BUYER` | `{ buyer_sig }` over the immutable contract commitment | `200 { lot_id, status: "ACTIVE" }` | `403`, `409 CONTRACT_ALREADY_SIGNED` |
| `GET /api/v1/lots/:id/contract` | All 6 Roles | `Authorization: Bearer` | Role-projected Contract DTO (`terms_enc` ONLY for seller/buyer/admin; milestones-only for `DRIVER`/`ENERGY`/`LAB`) | `403`, `404` |
| `POST /api/v1/lots/:id/energy` | `ENERGY_PROVIDER` | `{ irec_cert_id, mwh_redeemed, scope2_tco2_per_t, energy_sig }` | `200 { rev, curr_hash }` | `403`, `409` |
| `POST /api/v1/lots/:id/assay-parse` | `LAB_AUDITOR` | `multipart/form-data` PDF (`<=50MB`, `%PDF-`) | `200 { draft_id, pdf_sha256, extracted_fields[], box_2d[] }` | `422 SHADOW_ATTACK_DETECTED` |
| `POST /api/v1/lots/:id/assay-sign` | `LAB_AUDITOR` | `{ draft_id, approved_json_sha256, lab_sig }` | `200 { rev, state: "QUEUED_FOR_ANCHOR" }` | `409`, `422 HASH_MISMATCH` |
| `POST /api/v1/lots/:id/export-gate` | `CUSTOMS_BUYER` | `{ decision: "APPROVE"|"HOLD"|"BLOCK", reason_code, note, buyer_sig }` | `200 { status, audit_seq }` | `409 LOT_NOT_VERIFIED` |
| `POST /api/v1/sync/push` | `MINE_OPERATOR`, `DRIVER` | `{ device_id, mutations: [{ idempotency_key, lot_id, parent_hash, jcs_payload, sig }] }` | `200 { synced[], conflicts[] }` | `409 SYNC_CONFLICT` |
| `POST /api/v1/users/device-key` | All authenticated roles | Device UUID, Ed25519 public key, proof-of-possession | Registered per-user/per-device key | `401`, `422` |
| `GET /api/v1/public/passport/:lotCode` | `PUBLIC` (No Login) | Optional `?sun_uid=&sun_ctr=&sun_cmac=` | `200 PublicPassportDto` (zero driver PII, zero price) | `400` incomplete SUN; fail-closed when KMS/tag profile is unavailable |
| `GET /api/v1/public/qr-trust/:lotCode/:revision` | `PUBLIC` (No Login) | Authoritative lot/revision locator | Revision hash, signer-key snapshot, validity/revocation metadata | `404`, `409` |
| `POST /api/v1/admin/ntag-tags` | `SECURITY_ADMIN` | NTAG UID + SDM File Read Key | KMS-encrypted provisioning metadata; key is never returned | `403`, `422` |
| `GET/POST /api/v1/admin/sync-conflicts` | `SECURITY_ADMIN` | List or explicitly resolve preserved offline forks | Audited resolution | `403`, `409` |
| `POST /api/v1/tools/weighbridge/validate` | `MINE_OPERATOR`, `SECURITY_ADMIN` | CSV text up to 5 MiB | Valid rows + cell-level errors | `422`, `503` |
| `GET /api/v1/audit/logs` | `SECURITY_ADMIN` | `?lot_id=&role=&from=&to=&cursor=` | `200 { items: AuditLog7Col[], chain_valid: bool }` | `403` |
| `GET/POST /api/v1/admin/organizations` | `SECURITY_ADMIN` | List or provision DID organizations and their initial Ed25519 key | Redacted organization records | `403`, `409` |
| `GET/POST /api/v1/admin/users` | `SECURITY_ADMIN` | List or provision a role/org-compatible user and device key | Never returns password hashes | `403`, `409` |
| `POST /api/v1/admin/organizations/:id/rotate-key` | `SECURITY_ADMIN` + old org key | New key/version plus old-key `rotation_sig` | Revokes historical key and activates next version atomically | `409`, `422` |

## 3. Server-Side Secret Isolation
- `api-gateway` reads `RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `SENDSMS_MN_TOKEN`, `GEMINI_API_KEY`, `SUPABASE_SECRET_KEY`, `KMS_KEK_SECRET`, and `BOOTSTRAP_TOKEN` exclusively from server `.env`. Zero secrets are ever returned in responses or bundled into clients.
