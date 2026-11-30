# 02 · Задарсан Backend-ийн 9 модуль (v6.0)

| # | Модуль (`backend/...`) | Технологи | Үүрэг |
| :--- | :--- | :--- | :--- |
| 1 | `trust-core/` | Rust library | RFC 8785 Canonical JSON, SHA-256, Ed25519, **AES-256-GCM** off-chain envelope encryption, `effective_revision` FSM, EU CBAM/RMI EMRT дүрэм |
| 2 | `api-gateway/` | Rust (Axum) | HTTPS REST API, JWT, **6 дүрийн RBAC** (`MINE_OPERATOR`, `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN`), Desktop QR/NFC 60s login challenge, **Resend** (SMTP/API) + **SendSMS.mn** OTP |
| 3 | `sync-service/` | Rust | Flutter Android SQLite болон Desktop SQLite-аас ирэх `sync/push` & `pull`, `parent_hash` & `SYNC_CONFLICT` шийдвэрлэлт |
| 4 | `audit-service/` | Rust | 7 баганат Hash-Chained Audit Log (`prev_hash → curr_hash`) + Audit Bundle export |
| 5 | `messenger-service/` | Rust + Supabase Realtime | `lot_id` + `revision` доторх чат, автомат System Event, Resend/SendSMS.mn мэдэгдэл |
| 6 | `doc-parser/` | Python (FastAPI) | PDF/Excel → GS1 EPCIS 2.0 JSON бүтэцлэлт (шийдвэр гаргахгүй) |
| 7 | `chain-anchor/` | Solidity + Worker | `CarbonPassportAnchor` (BNB Testnet / Anvil) — event-driven `lotId`, `docHash`, `rev`, `geoHash`, `status` (блок болгон дээр биш) |
| 8 | `database/` | Supabase PG & SQLite | Үндсэн хүснэгтүүд, `NO UPDATE/DELETE` trigger, **6 дүрийн RLS**, синтетик seeds |
| 9 | `ai-assistant/` | Python / Node + Gemini API | **Google Gemini API + RAG** (0 локал GPU workstation): SGS/ALS PDF → structured JSON extraction (Screen 17) ба Compliance Q&A; **Ed25519 түлхүүрт огт хүрэхгүй** (Human-in-the-Loop) |

## Deep-Verified Rust, Supabase & Solidity Production Rules (Pool 4 · v7.0)
- **Rust Crate Baseline (Nov 2026):** `axum 0.8.9`, `ed25519-dalek 3.0.0` (MSRV 1.85; ALWAYS use `verify_strict()`), `aes-gcm 0.11.1` (`AeadInOut` + `zeroize`), `argon2 0.6.0` (**MUST wrap in `tokio::task::spawn_blocking` + `Semaphore`** so 19 MiB / 150ms login hashing never stalls Tokio workers), `jsonwebtoken 11.1.0` (pin `Algorithm::EdDSA`), and **`alloy`** (replaces deprecated `ethers-rs`) ([axum](https://docs.rs/axum/latest/axum/); [ed25519-dalek](https://docs.rs/crate/ed25519-dalek/latest); [alloy-core](https://docs.rs/crate/alloy-core/latest)).
- **Supabase Append-Only Hash Chain & RLS:**
  - `REVOKE UPDATE, DELETE, TRUNCATE` from `anon, authenticated, app_writer` + `BEFORE UPDATE OR DELETE OR TRUNCATE` blocking trigger.
  - **Supavisor Pooling Fix:** NEVER use session-level `pg_advisory_lock` — ALWAYS acquire **`SELECT pg_advisory_xact_lock(hashtext('audit_chain:' || chain_id::text))`** inside the insert transaction + `UNIQUE (chain_id, seq)` backstop ([Aquilabot/hashchain](https://github.com/Aquilabot/hashchain)).
  - Set `WITH (security_invoker = true)` on all views; wrap `auth.uid()`/`auth.jwt()` in `(select ...)` in RLS policies ([Supabase RLS Docs](https://supabase.com/docs/guides/database/postgres/row-level-security)).
  - **Empty-DB First-Admin Bootstrap:** `SECURITY DEFINER` RPC (`bootstrap_first_admin`) acquiring `pg_advisory_xact_lock`, verifying `NOT EXISTS (role = 'SECURITY_ADMIN')` + out-of-band `BOOTSTRAP_TOKEN`, and logging to `audit_logs`.
- **Offline Sync & Solidity `CarbonPassportAnchor`:**
  - SQLite WAL + transactional outbox (`UNIQUE (device_id, idempotency_key)` via `ON CONFLICT DO NOTHING` in Postgres); `SELECT curr_hash ... FOR UPDATE` compares `parent_hash` → mismatch returns `409 SYNC_CONFLICT` (never silent LWW).
  - Contract inherits OpenZeppelin v5 `AccessControlDefaultAdminRules` (`ANCHOR_ROLE`), EIP-712 typed data + per-signer `nonces[signer]++` + `deadline` + `AlreadyAnchored()` guard ([OpenZeppelin v5 Access](https://docs.openzeppelin.com/contracts/5.x/api/access)).
