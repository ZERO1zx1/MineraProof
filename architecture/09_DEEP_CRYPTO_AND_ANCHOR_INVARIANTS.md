# 09 · Deep Cryptographic, JCS, Envelope Encryption & EVM Anchor Invariants (Pool 2 · v7.0)

## 1. Cross-Language RFC 8785 (JCS) + Ed25519 Pinning (Rust / TS / Dart)
- **Library Pinning (MANDATORY):**
  - **Rust (`trust-core`):** `serde_json_canonicalizer` (uses `ryu-js`, UTF-16 key sort). **NEVER use `serde_jcs 0.1.0`** (sorts by code point, causing 10.2% cross-library signature splits) ([Offensive Technology, Aug 2026](https://offensive.technology/blog/jcs-signature-verification-split.html)).
  - **TypeScript (`frontend`):** `canonicalize` or `json-canonicalize` (`strictUndefined: true`).
  - **Dart (`mobile`):** `json_canonicalizer ^1.1.0` (`allowInvalidUnicode: false`; NEVER use Google's `canonical_json`).
- **Determinism Rules:**
  1. String-encode all high-precision decimals (tonnage, Cu %, `tCO2e`) and any integer outside `±(2^53 - 1)` ([RFC 8785 §3.1](https://www.rfc-editor.org/rfc/rfc8785.html)).
  2. Enforce **Unicode NFC normalization at UI/API ingress** for Mongolian Cyrillic (`й`, `ё`, `ө`, `ү`) *before* JCS — never normalize inside the canonicalizer.
  3. Reject duplicate JSON keys and `NaN`/`Infinity`/`-0.0` before signing.
  4. Domain-separated hash-then-sign: `SHA-256(JCS_UTF8)` → sign `b"MineraProof-Passport-v1:" || digest`. Verify strictly (`ed25519-dalek` `verify_strict()`, `@noble/ed25519` `zip215: false`; pure-Dart `cryptography` on Android).

## 2. Off-Chain AES-256-GCM Envelope Encryption Hardening
- Generate a **fresh 256-bit DEK per passport revision** (prevents NIST SP 800-38D $2^{32}$ random-nonce collisions across offline devices) with a 96-bit (12-byte) CSPRNG nonce ([NIST SP 800-38D](https://nvlpubs.nist.gov/nistpubs/legacy/sp/nistspecialpublication800-38d.pdf)).
- **Unambiguous AAD:** Use `JCS({"lot_id": ..., "rev": ..., "org_did": ...})` (never naive `|` concatenation) on BOTH payload encryption and KMS DEK wrapping ([IBM Cloud Key Protect](https://cloud.ibm.com/docs/key-protect?topic=key-protect-envelope-encryption)).
- **Zero-Breakage KEK Rotation:** Anchor `SHA-256(JCS(plaintext))` on-chain (never ciphertext hash). Rotating `KEK_v1 → KEK_v2` only re-wraps the DEK without altering ciphertext or historical on-chain anchors.

## 3. Event-Driven EVM Anchoring & FSM Invariants
- **Gas Economics (BSC / opBNB 2026):** Emit `LOG3`/`LOG4` (`~2,387` gas) vs. cold `SSTORE` (`22,100` gas). At BSC's `0.05 gwei` (~$0.0015/tx, 0.45s block time) or opBNB (`~$0.001/tx`, 0.25s), hybrid per-lot + Merkle batching is sub-cent ([opBNB Gas & Fees](https://docs.bnbchain.org/bnb-opbnb/core-concepts/gas-and-fees/); [BscScan Gas Tracker](https://bscscan.com/gastracker)).
- **5 FSM Invariants (`latest_revision` vs. `effective_revision`):**
  1. `0 <= effective_revision <= latest_revision` always holds; `effective_revision` advances only after on-chain finality.
  2. Every revision `r` signs `prev_rev = r - 1` + `prev_jcs_hash` (optimistic concurrency).
  3. Reorged/dropped `ANCHOR_SUBMITTED` reverts to `QUEUED_FOR_ANCHOR` without advancing `effective_revision`.
  4. External verifiers (buyers/customs) always resolve `effective_revision` by default.
  5. `REVOKED` / `VOIDED` dominates and never silently rolls back to `r - 1`.
