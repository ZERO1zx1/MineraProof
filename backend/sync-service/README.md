# `backend/sync-service/` — Offline-First SQLite-to-Postgres Sync & Conflict Engine (Rust · v8.0)

## 1. Offline Mutation Outbox Protocol
Both Flutter Mobile (`drift` SQLite WAL) and Tauri v2 Desktop (`sqlx` SQLite WAL) write local mutations + a sync outbox row atomically in a single SQLite transaction. Every outbox payload carries:
- `device_id` (UUID bound to Keystore/Stronghold key)
- `idempotency_key` (client UUIDv7)
- `lot_id`, `parent_hash` (last-known server `curr_hash` on device)
- `canonical_payload` (RFC 8785 JCS) + `ed25519_signature`

## 2. Server-Side Push & Pull Processing (`POST /api/v1/sync/push`, `GET /api/v1/sync/pull`)
1. **Idempotency Gate:** Execute `INSERT INTO sync_idempotency (device_id, idempotency_key, ...) ON CONFLICT DO NOTHING` inside the domain DB transaction. If already present, return the cached response immediately (zero duplicate writes on flaky 4G retries).
2. **Signature & RBAC Verification:** Call `trust-core::verify_strict()` on `ed25519_signature` and validate actor role permissions.
3. **Optimistic Concurrency Lock:** Execute `SELECT curr_hash, latest_revision FROM lots WHERE id = $1 FOR UPDATE`.
   - **If `curr_hash == mutation.parent_hash`:** Apply mutation, increment `latest_revision`, update `curr_hash`, append to `audit_logs`, commit, and return `200 OK` with new `curr_hash`.
   - **If `curr_hash != mutation.parent_hash`:** NEVER apply silent Last-Write-Wins (LWW). Record rejected delta + server head in `sync_conflicts`, log conflict in `audit_logs`, and return **`409 SYNC_CONFLICT`** with `{ server_head_hash, server_revision, conflict_id }`.
4. **Pull Delta (`GET /api/v1/sync/pull?since_seq=N`):** Streams role-filtered lot revisions, revocation (`VOIDED`) updates, and conflict notices back to the client SQLite cache.

## 3. Conflict Resolution UX Contract
- Mobile/Desktop displays the `409 SYNC_CONFLICT` badge in the 5-state Sync Bar and conflict drawer; operator/auditor inspects the 2-column diff and submits a new signed revision `r = server_revision + 1` referencing `server_head_hash`.
