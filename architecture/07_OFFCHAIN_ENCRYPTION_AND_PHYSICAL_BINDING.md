# 07 — Off-Chain Envelope Encryption, Event-Driven Anchoring & Physical Binding

## 1. Off-Chain Envelope Encryption (AES-256-GCM — Zero Heavy Hardware)
Commercial contracts, pricing, and full laboratory assay PDFs are **never** written to a public blockchain.
- **Algorithm:** Per-file **AES-256-GCM** authenticated encryption with a fresh 12-byte random nonce and Associated Authenticated Data (`AAD = lot_id | revision_id | org_did`) ([CSA Multi-Cloud KMS, Jul 2026](https://cloudsecurityalliance.org/artifacts/multi-cloud-kms); [arXiv 2603.16735](https://arxiv.org/html/2603.16735v1)).
- **Envelope Wrapping:** Each file's Data Encryption Key (**DEK**) is wrapped by a non-exportable Key Encryption Key (**KEK**) managed by KMS/vault; authorized buyers/auditors receive scoped decryption grants without exposing plaintext to storage operators.
- **Performance:** AES-256-GCM + SHA-256 + Ed25519 processes a 1 MB lab PDF in **< 2 ms** on a standard single-core cloud instance or Redmi Note 12 Pro smartphone. **Zero dedicated GPU or multi-workstation clusters are required.**

## 2. Event-Driven On-Chain Anchoring (Never Per-Block)
- MineraProof does **not** hash every block or run continuous validator nodes.
- On-chain anchoring is strictly **event-driven**: a single 32-byte `SHA-256` commitment (`canonical_payload_hash`, `encrypted_blob_hash`, `effective_revision`, `timestamp`) is written to BNB Testnet / Anvil (and L2/rollup in production) **only when a lot state transitions** (`Issued`, `LabVerified`, `RevisionSuperseded`, `Voided`) ([MDPI Layer 2 Provenance, 2026](https://www.mdpi.com/2076-3417/16/18/9296)).
- Even 100 export lots/day generate only a few hundred tiny transactions—costing fractions of a cent per lot on L2.

## 3. Four-Layer Physical-to-Digital Binding (Solving "Garbage-In / Swapped Cargo")
A cryptographic hash alone cannot stop physical bag substitution without physical controls. MineraProof enforces 4 interlocking layers:
1. **Tamper-Evident Physical QR/NFC Seal:** Each bulk bag or container is locked with a single-use steel/polymer seal bearing the `<200B Ed25519+CBOR` QR code (Screen 15), binding `seal_serial_id` into the signed lot payload.
2. **Multi-Point Mass Balance (Weighbridge Reconciliation):** Mine weighbridge CSV (Tauri Desktop), border checkpoint weight, and smelter/buyer receiving weight must reconcile within tolerance; anomalies trigger Escalation Alerts (Screen 18).
3. **Independent Three-Party Cross-Signing (OECD Step 4):** A mine cannot self-certify. An accredited independent ISO/IEC 17025 lab (SGS-IMME / ALS UB) signs the sample assay with its own Ed25519 key, and an energy provider/issuer (OLOLT I-REC) signs the Scope 2 certificate. Any mismatch freezes `effective_revision` and blocks the Export Gate (Screen 25).
4. **Offline Field Telemetry:** Flutter Android APK captures GPS coordinates (verified against MRPAMA `MV-` concession GeoJSON polygon), photo hashes, and hardware-backed Android Keystore timestamps at the exact point of loading.

## 4. Battery-Free Tag Trade-Off & Online Mobile GPS (v6.0)
- Physical tags remain **compact, passive (battery-free) QR/NFC inlays** to avoid per-lot battery cost and -35°C Gobi winter failure; GPS telemetry is offloaded to the **Flutter Mobile App** (online live tracking + offline SQLite checkpoint buffer).
