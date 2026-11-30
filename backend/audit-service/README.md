# `backend/audit-service/` — 7-Column Hash-Chained Audit Ledger & Export Bundle (Rust · v8.0)

## 1. Canonical 7-Column Audit Record
Every security-relevant mutation (lot creation, GPS handoff, I-REC bind, lab PDF parse/sign, Export Gate decision, key rotation, failed OTP/QR login, sync conflict) appends one immutable row:
1. `seq` (monotonic `BIGINT` per `chain_id`) + `created_at` (ISO-8601 UTC)
2. `actor_id` + `role` (6-role RBAC enum)
3. `event_type` (e.g., `LOT_CREATED`, `ASSAY_SIGNED`, `EXPORT_GATE_BLOCK`, `SYNC_CONFLICT`, `KEY_ROTATED`)
4. `lot_id` + `rev_num`
5. `source_client` (`ANDROID_APK` | `TAURI_DESKTOP` | `WEB_PORTAL` | `CHAIN_WORKER`) + location/IP metadata
6. `prev_hash` → `curr_hash = SHA-256(prev_hash || seq || created_at || actor_id || event_type || payload_jcs_sha256)`
7. `sig_valid` (`true`/`false` verified via `trust-core::verify_strict()`)

## 2. Tamper Verification & External Anchoring
- `GET /api/v1/audit/verify?chain_id=...` walks the chain sequentially, recomputing every `curr_hash` from `prev_hash` starting at genesis `0x00..00`. Any broken link flags `BROKEN_CHAIN` in UI Column 7.
- Because a database superuser could theoretically rewrite a local table, `chain-anchor` periodically anchors the audit chain head (`curr_hash` + `seq`) to `CarbonPassportAnchor` on BNB Testnet/L2.

## 3. Audit Bundle Export (`GET /api/v1/audit/export/:lotId`)
Generates a deterministic JSON audit bundle containing the lot's redacted passport projection, revision history, signatures/hashes, and the lot-scoped audit-chain slice. The response includes `bundle_sha256` for external transfer integrity. A PDF rendition, live chain receipt, and a contract-specific Merkle proof are separate deployment/export concerns and are never fabricated when unavailable. PII redaction uses tombstones rather than row deletion so hash links remain intact.
