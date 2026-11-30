# `backend/database/` — Exhaustive PostgreSQL Schema, Triggers, 6-Role RLS & Bootstrap Spec (v9.0)

## 1. Deployment Baseline
- **Initial State:** Production database launches **100% empty** (`0` synthetic lots, `0` hardcoded demo users). Synthetic records (`is_synthetic = true`) live strictly in `fixtures/` and isolated CI test databases.
- **Connection Pooling Rule (Supabase Supavisor):** Transaction pooling breaks session-level `pg_advisory_lock` and `LISTEN/NOTIFY`. All hash-chain writes MUST use transaction-scoped **`pg_advisory_xact_lock(...)`**; `messenger-service` `LISTEN/NOTIFY` workers MUST use the direct (non-pooled) Postgres URL.

## 2. Exact Relational Schema (12 Tables)

### Table 1: `organizations`
| Column | Type | Constraints | Purpose |
| :--- | :--- | :--- | :--- |
| `id` | `UUID` | `PRIMARY KEY DEFAULT gen_random_uuid()` | Organization identifier |
| `did` | `TEXT` | `UNIQUE NOT NULL` | Decentralized Identifier (`did:web:mineraproof.mn:org:<slug>`) |
| `name` | `TEXT` | `NOT NULL` | Legal entity name (Unicode NFC normalized) |
| `org_type` | `TEXT` | `CHECK (org_type IN ('MINE','TRANSPORT','ENERGY','LAB','BUYER_CUSTOMS','REGULATOR'))` | Entity classification |
| `mrpam_reg_no` | `TEXT` | `NULL` | State / MRPAMA registration number |
| `accreditation_id` | `TEXT` | `NULL` | ISO/IEC 17025 lab ID (e.g., `MNAS TL09`) or I-REC issuer ID |
| `active_pubkey_ed25519` | `TEXT` | `NOT NULL` | Hex/Base64URL 32-byte Ed25519 public key |
| `key_version` | `INT` | `NOT NULL DEFAULT 1` | Increments on key rotation (Screen 16) |
| `created_at` | `TIMESTAMPTZ` | `NOT NULL DEFAULT now()` | Creation timestamp |

### Table 2: `org_key_history`
| Column | Type | Constraints | Purpose |
| :--- | :--- | :--- | :--- |
| `id` | `UUID` | `PRIMARY KEY` | Key history record |
| `org_id` | `UUID` | `REFERENCES organizations(id)` | Owning organization |
| `key_version` | `INT` | `NOT NULL` | Monotonic key version |
| `pubkey_ed25519` | `TEXT` | `NOT NULL` | Historical public key (preserved to verify old lots) |
| `valid_from` | `TIMESTAMPTZ` | `NOT NULL` | Activation timestamp |
| `revoked_at` | `TIMESTAMPTZ` | `NULL` | Non-null once rotated/revoked |
| `revoke_reason` | `TEXT` | `NULL` | Rotation / compromise justification |

### Table 3: `users` & `user_roles`
- `users`: `id UUID PK`, `org_id UUID FK`, `email TEXT UNIQUE`, `phone_e164 TEXT UNIQUE CHECK (phone_e164 ~ '^\+976[689][0-9]{7}$')`, `password_phc TEXT NOT NULL` (Argon2id PHC string), `full_name TEXT NOT NULL`, `vehicle_plate TEXT NULL` (for `DRIVER`), `device_pubkey_ed25519 TEXT NULL` (Android Keystore / Stronghold public key), `is_active BOOLEAN DEFAULT true`, `created_at TIMESTAMPTZ`.
- `user_roles`: `user_id UUID PK REFERENCES users(id)`, `role TEXT NOT NULL CHECK (role IN ('MINE_OPERATOR','DRIVER','ENERGY_PROVIDER','LAB_AUDITOR','CUSTOMS_BUYER','SECURITY_ADMIN'))`, `assigned_by UUID`, `assigned_at TIMESTAMPTZ DEFAULT now()`. **Direct client `INSERT`/`UPDATE`/`DELETE` is 100% REVOKEd.**

### Table 4: `lots`
| Column | Type | Constraints | Purpose |
| :--- | :--- | :--- | :--- |
| `id` | `UUID` | `PRIMARY KEY` | Internal lot UUID |
| `lot_code` | `TEXT` | `UNIQUE NOT NULL` | Human lot ID (`MN-CU-2026-XXXX`) |
| `org_id` | `UUID` | `NOT NULL REFERENCES organizations(id)` | Producing mine |
| `driver_user_id` | `UUID` | `NULL REFERENCES users(id)` | Assigned `DRIVER` |
| `mv_license` | `TEXT` | `NOT NULL` | MRPAMA mining license (`MV-xxxxxx`) |
| `concession_geojson` | `JSONB` | `NOT NULL` | RFC 7946 CCW WGS 84 polygon |
| `seal_uid_ntag424` | `TEXT` | `UNIQUE NULL` | 7-byte hex UID of NTAG 424 DNA physical tag |
| `seal_last_ctr` | `INT` | `NOT NULL DEFAULT 0` | Monotonic 24-bit `SDMReadCtr` anti-cloning counter |
| `latest_revision` | `INT` | `NOT NULL DEFAULT 0` | Highest signed revision |
| `effective_revision` | `INT` | `NOT NULL DEFAULT 0` | Highest on-chain finalized, non-voided revision |
| `status` | `TEXT` | `NOT NULL` | `DRAFT` / `SIGNED_PENDING_SYNC` / `QUEUED_FOR_ANCHOR` / `ANCHOR_SUBMITTED` / `ANCHORED_EFFECTIVE` / `DISPUTED` / `VOIDED` |
| `curr_hash` | `CHAR(64)` | `NOT NULL` | Current SHA-256 head for `parent_hash` optimistic concurrency |
| `commercial_price_enc` | `BYTEA` | `NULL` | AES-256-GCM ciphertext of contract price (**excluded from `DRIVER` and `PUBLIC` views**) |
| `is_synthetic` | `BOOLEAN` | `NOT NULL DEFAULT false` | Must be `false` in production |

### Table 5: `lot_revisions`
- `id UUID PK`, `lot_id UUID FK`, `rev_num INT NOT NULL`, `UNIQUE (lot_id, rev_num)`, `prev_jcs_hash CHAR(64) NOT NULL`, `jcs_sha256 CHAR(64) NOT NULL`, `net_weight_t TEXT NOT NULL`, `cu_grade_pct TEXT NULL`, `moisture_pct TEXT NULL`, `irec_cert_id TEXT NULL`, `scope2_tco2_per_t TEXT NULL`, `lab_pdf_sha256 CHAR(64) NULL`, `wrapped_dek BYTEA NOT NULL`, `kek_version INT NOT NULL`, `nonce_12b BYTEA NOT NULL`, `ciphertext_uri TEXT NOT NULL`, `mine_sig TEXT NOT NULL`, `energy_sig TEXT NULL`, `lab_sig TEXT NULL`, `anchor_tx_hash TEXT NULL`, `anchor_block BIGINT NULL`, `state TEXT NOT NULL`, `created_at TIMESTAMPTZ`.

### Table 6: `gps_checkpoints`
- `id UUID PK`, `lot_id UUID FK`, `driver_user_id UUID FK`, `lat DOUBLE PRECISION NOT NULL`, `lon DOUBLE PRECISION NOT NULL`, `accuracy_m REAL NOT NULL`, `recorded_at_utc TIMESTAMPTZ NOT NULL`, `synced_at_utc TIMESTAMPTZ DEFAULT now()`, `inside_corridor BOOLEAN`, `device_sig TEXT NOT NULL`.

### Table 7: `audit_logs` (Strict Append-Only Hash Chain)
- `chain_id TEXT NOT NULL`, `seq BIGINT NOT NULL`, `PRIMARY KEY (chain_id, seq)`, `created_at TIMESTAMPTZ NOT NULL DEFAULT now()`, `actor_id UUID`, `role TEXT NOT NULL`, `event_type TEXT NOT NULL`, `lot_id UUID NULL`, `rev_num INT NULL`, `source_client TEXT NOT NULL`, `prev_hash CHAR(64) NOT NULL`, `curr_hash CHAR(64) NOT NULL`, `payload_jcs_sha256 CHAR(64) NOT NULL`, `sig_valid BOOLEAN NOT NULL`, `UNIQUE (chain_id, prev_hash)`.
- **Immutability Enforcement:**
  1. `REVOKE UPDATE, DELETE, TRUNCATE ON TABLE public.audit_logs FROM anon, authenticated, app_writer;`
  2. `BEFORE UPDATE OR DELETE OR TRUNCATE` trigger unconditionally executes `RAISE EXCEPTION 'audit_logs is strictly append-only';`.
  3. Every insert runs `SELECT pg_advisory_xact_lock(hashtext('audit_chain:' || p_chain_id));` before reading the tail `curr_hash` (genesis uses `repeat('0', 64)`).

### Tables 8–10: `sync_idempotency`, `sync_conflicts`, `otp_challenges`, `remote_auth_sessions`
- `sync_idempotency`: `PRIMARY KEY (device_id, idempotency_key)`, `status_code INT`, `response_json JSONB`, `created_at TIMESTAMPTZ`.
- `sync_conflicts`: `id UUID PK`, `lot_id UUID FK`, `device_id UUID`, `expected_parent_hash CHAR(64)`, `server_head_hash CHAR(64)`, `rejected_payload JSONB`, `resolved_at TIMESTAMPTZ NULL`, `resolved_by UUID NULL`.
- `otp_challenges`: `id UUID PK`, `channel TEXT CHECK (channel IN ('RESEND_EMAIL','SENDSMS_MN'))`, `target_hash CHAR(64)`, `otp_hash TEXT`, `attempts INT DEFAULT 0`, `expires_at TIMESTAMPTZ` (5 min), `consumed_at TIMESTAMPTZ NULL`.
- `remote_auth_sessions`: `jti UUID PK`, `desktop_fingerprint CHAR(43)`, `desktop_pubkey TEXT`, `match_code CHAR(3)`, `desktop_ip TEXT`, `desktop_os TEXT`, `status TEXT`, `expires_at TIMESTAMPTZ` (60s), `consumed_at TIMESTAMPTZ NULL`.

### Tables 11–12: `lot_contracts` & `contract_milestones` (Contract-Inside-Passport Engine)
- `lot_contracts`: `id UUID PK`, `lot_id UUID UNIQUE NOT NULL REFERENCES lots(id)`, `contract_ref_code TEXT UNIQUE NOT NULL`, `seller_org_id UUID NOT NULL REFERENCES organizations(id)`, `buyer_org_id UUID NOT NULL REFERENCES organizations(id)`, `contract_pdf_sha256 CHAR(64) NULL`, `terms_enc BYTEA NOT NULL` (AES-256-GCM encrypted commercial price, incoterms & SLA penalties — **strictly excluded from `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`, and `PUBLIC` views**), `terms_jcs_sha256 CHAR(64) NOT NULL`, `seller_sig TEXT NOT NULL`, `buyer_sig TEXT NULL`, `status TEXT NOT NULL CHECK (status IN ('DRAFT','ACTIVE','FULFILLED','DISPUTED','VOIDED'))`, `created_at TIMESTAMPTZ NOT NULL DEFAULT now()`.
- `contract_milestones`: `id UUID PK`, `contract_id UUID NOT NULL REFERENCES lot_contracts(id)`, `lot_id UUID NOT NULL REFERENCES lots(id)`, `assigned_role TEXT NOT NULL CHECK (assigned_role IN ('MINE_OPERATOR','DRIVER','ENERGY_PROVIDER','LAB_AUDITOR','CUSTOMS_BUYER'))`, `assigned_user_id UUID NULL REFERENCES users(id)`, `milestone_code TEXT NOT NULL CHECK (milestone_code IN ('LOT_SEALED','GPS_TRANSIT_VERIFIED','IREC_ATTACHED','ASSAY_SIGNED','EXPORT_GATE_CLEARED'))`, `due_at_utc TIMESTAMPTZ NULL`, `completed_at_utc TIMESTAMPTZ NULL`, `evidence_sig_hash CHAR(64) NULL`, `status TEXT NOT NULL CHECK (status IN ('PENDING','IN_PROGRESS','COMPLETED','OVERDUE','DISPUTED'))`, `UNIQUE (contract_id, milestone_code)`.
- **Contract RLS Boundary:**
  - `lot_contracts.terms_enc` is readable ONLY when `auth.jwt()->>'role' IN ('MINE_OPERATOR','CUSTOMS_BUYER','SECURITY_ADMIN')` AND the caller's `org_id` matches `seller_org_id` or `buyer_org_id` (or `SECURITY_ADMIN`).
  - `contract_milestones` is readable by assigned actors so each role sees their exact contractual deliverable and deadline without ever decrypting commercial pricing; `public_passport_view` exposes only aggregate milestone completion counts (`completed_milestones / total_milestones`).

## 3. 6-Role RLS Matrix & Views
- All views MUST declare **`WITH (security_invoker = true)`**.
- `public_passport_view`: Exposes ONLY `lot_code`, `mv_license`, `effective_revision`, `status`, `lab_pdf_sha256`, `irec_cert_id`, `anchor_tx_hash`. **Excludes `driver_user_id`, `vehicle_plate`, `commercial_price_enc`.**
- `driver_lots_view`: Scoped to `driver_user_id = (select auth.uid())`. **Excludes `commercial_price_enc`.**
- Policy performance: Always wrap `auth.uid()` and `auth.jwt()` inside `(select ...)` so Postgres evaluates once per statement.

## 4. Empty-DB First-Admin Bootstrap (`bootstrap_first_admin`)
1. `SECURITY DEFINER SET search_path = ''` RPC `public.bootstrap_first_admin(p_token TEXT, p_email TEXT, p_phone TEXT, p_password_phc TEXT, p_full_name TEXT)`.
2. Acquires `pg_advisory_xact_lock(hashtext('bootstrap_first_admin'))`.
3. Verifies `NOT EXISTS (SELECT 1 FROM public.user_roles WHERE role = 'SECURITY_ADMIN')` AND constant-time comparison of `p_token` against server `BOOTSTRAP_TOKEN`.
4. Inserts user + `SECURITY_ADMIN` role + genesis `audit_logs` entry atomically. Subsequent calls always return `403 ALREADY_BOOTSTRAPPED`.
