# `backend/trust-core/` — Cryptographic & Finite State Machine Core (Rust Library · v8.0)

## 1. Role in System
Pure, stateless Rust library crate imported by `api-gateway`, `sync-service`, `audit-service`, and `chain-anchor`. Owns all deterministic hashing, canonicalization, Ed25519 verification, AES-256-GCM off-chain envelope encryption, and `latest_revision` vs. `effective_revision` state transitions.

## 2. Exact Crate Pinning (Nov 2026 Verified)
- `serde_json_canonicalizer` — RFC 8785 JCS (`ryu-js` float serializer + UTF-16 code-unit key sort). **BANNED:** `serde_jcs 0.1.0` (10.2% cross-language verification split).
- `ed25519-dalek = "3.0.0"` (MSRV 1.85; `pkcs8`, `pem`, `zeroize`) — ALWAYS call `VerifyingKey::verify_strict()` to reject weak/small-order keys and RFC 8032 malleable scalars (`S >= L`). Never enable `legacy_compatibility`.
- `aes-gcm = "0.11.1"` (`AeadInOut` + `zeroize`) — `Aes256Gcm` (256-bit DEK, 96-bit CSPRNG nonce, 128-bit auth tag).
- `cbor2` (`KeyOrder::Bytewise`) — RFC 8949 §4.2.1 deterministic CBOR + COSE_Sign1 (`alg = -19` per RFC 9864; accept `-8` on verify).
- `sha2` — SHA-256 lowercase 64-char hex digests.

## 3. Canonicalization & Signing Contract
1. **Ingress Normalization:** UI/API normalizes all Mongolian Cyrillic strings (`й`, `ё`, `ө`, `ү`) to **Unicode NFC** before invoking `trust-core`. Reject duplicate JSON keys, `NaN`, `Infinity`, `-0.0`, and raw integers outside `±(2^53 - 1)`.
2. **String-Encoded Precision:** Tonnage, moisture %, Cu %, and `tCO2e` MUST be JSON strings (e.g., `"22.3500"`).
3. **Domain-Separated Signing:** `digest = SHA-256(JCS_UTF8)` → Ed25519 sign `b"MineraProof-Passport-v1:" || digest`.
4. **Off-Chain Envelope Encryption:** Generate fresh 256-bit DEK per revision; bind `AAD = JCS({"lot_id": ..., "rev": ..., "org_did": ...})` on BOTH payload encryption and KMS KEK wrap. On-chain anchor ALWAYS commits to `SHA-256(JCS(plaintext))` so KEK rotation never breaks historical anchors.

## 4. Revision Finite State Machine (`latest_revision` vs. `effective_revision`)
- States: `DRAFT` → `SIGNED_PENDING_SYNC` → `QUEUED_FOR_ANCHOR` → `ANCHOR_SUBMITTED` → `ANCHORED_EFFECTIVE` → `SUPERSEDED` | `REVOKED` (`VOIDED`).
- **Invariants:**
  - `0 <= effective_revision <= latest_revision` at all times.
  - Revision `r` MUST sign `prev_rev = r - 1` and `prev_jcs_hash`.
  - `effective_revision` advances ONLY after on-chain finality; reorged txs revert `ANCHOR_SUBMITTED → QUEUED_FOR_ANCHOR`.
  - `REVOKED` / `VOIDED` dominates and freezes the Export Decision Gate until a corrective revision is `ANCHORED_EFFECTIVE`.
