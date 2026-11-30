# `fixtures/lot-cu01-rev1-conflict/` — Assay Revision Diff & Offline `SYNC_CONFLICT` Fixture (`is_synthetic: true` · v9.0)

## 1. Scenario A — Corrected Lab Assay (`Rev.0 → Rev.1`)
- **`Rev.0` (`sgs_rev0_synthetic.pdf`):** `cu_grade_pct: "22.3500"`, `moisture_pct: "8.4000"`, `state: "SUPERSEDED"`.
- **`Rev.1` (`sgs_rev1_synthetic.pdf`):** `cu_grade_pct: "21.9000"`, `moisture_pct: "8.9500"`, `prev_rev: 0`, `prev_jcs_hash: <Rev0_JCS_SHA256>`, `state: "ANCHORED_EFFECTIVE"`.
- **Assertions:**
  - 2-Column Revision Diff UI displays `− 22.3500` / `+ 21.9000` (`~ -0.4500%`) and `− 8.4000` / `+ 8.9500` (`~ +0.5500%`).
  - `Rev.0` remains immutable in `lot_revisions` and `audit_logs` (`NO UPDATE/DELETE` trigger verified).
  - `effective_revision` advances `0 → 1` ONLY after `LAB_AUDITOR` Ed25519 sign-off + on-chain receipt.

## 2. Scenario B — Offline Fork (`SEC-SYNC-01`)
- Both `mobile-A` and `mobile-B` start from `parent_hash = H0` (`Rev.0`) while offline.
- `mobile-A` reconnects first and pushes mutation `H1` (`parent_hash = H0`, `idempotency_key = K1`) → server returns `200 OK`, updates `curr_hash = H1`.
- `mobile-B` reconnects second and pushes mutation `H2` (`parent_hash = H0`, `idempotency_key = K2`) → server MUST return **`409 SYNC_CONFLICT`** with `{ server_head_hash: H1, server_revision: 1, conflict_id }`.
- Re-sending `mobile-A` with `K1` returns cached `200 OK` (idempotency verified, zero duplicate rows).
