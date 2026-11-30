# Implementation status

Audited against all files in `context/` and `architecture/` on 2026-11-30.

## Implemented and executable without production credentials

- Rust workspace: strict RFC 8785/JCS, Ed25519 domain verification, AES-256-GCM envelopes, finality/reorg FSM, 6-role Axum API, PostgreSQL persistence, offline genesis/revision sync, conflict preservation/resolution, audit verification/export, and deterministic messenger escalation routing.
- PostgreSQL 17 / Supabase: migrations `0001`–`0011`, complete RLS coverage, security-invoker views, append-only guards, SECURITY DEFINER privilege revocation, FK/hot-path indexes, per-device keys, conflict resolution metadata, notification outbox, refresh-token families, and encrypted NTAG SDM key storage.
- NTAG 424 DNA: Security Admin provisioning, KMS-wrapped per-tag keys, NXP AN12196 SV2/session-key/truncated-CMAC verification, lot/tag binding, atomic monotonic counter replay protection, and fail-closed unsupported-profile behavior.
- Flutter Android: real generated Android project, Keystore-backed biometric encryption of the Ed25519 seed, Strong Biometric per key read/sign operation, registered per-device keys, Drift five-table offline store, atomic offline lot genesis, FIFO sync/GPS/message queues, foreground GPS, COSE_Sign1 `alg=-19` Base45 QR, NTAG SUN scan, and mobile approval of 60-second Desktop challenges.
- Tauri v2: native HTTP, Argon2-derived Stronghold session storage, SQLite migrations/outbox, locally rendered passwordless QR challenge, password fallback, and authenticated `File → Validate → Offline Submit` weighbridge flow through the single API gateway.
- Next.js: public lookup and camera QR scan, PII/price-redacted passport, MapLibre v6 concession polygon, local PDF tamper verifier, HttpOnly-cookie BFF auth, six role workbenches, human-readable result panels with technical JSON collapsed, NTAG provisioning, and sync conflict administration.
- FastAPI parser and Gemini boundary: PDF shadow defense, CSV partial validation, EPCIS/EMRT adapters, schema-constrained extraction, and human-only signature authority.
- Alloy/Solidity anchor: AccessControl/EIP-712 contract, event-driven relayer, four-confirmation finality, and reorg handling.

## Activated when the final server `.env` is supplied

- Supabase/PostgreSQL connection, EdDSA JWT keys, KMS KEK, one-time bootstrap, Turnstile, Resend, SendSMS.mn, Gemini, and BNB/opBNB RPC/signer credentials.
- All values above remain server-only. Mobile/Desktop/browser bundles accept only public API URL and publishable values.
- Missing provider/KMS configuration fails closed; no fake provider success is substituted.

## External validation still required

- Install the generated arm64 APK on the Redmi Note 12 Pro, enroll a Class 3 biometric, and exercise Keystore-backed secret encryption, NFC, foreground GPS, camera, and background restrictions on the physical device. AndroidKeyStore does not expose Ed25519 signing, so the seed is hardware-key-wrapped rather than a non-exportable Ed25519 key handle.
- Provision a real NTAG 424 DNA with the supported `PLAIN_UID_COUNTER_EMPTY_INPUT` SDM profile and validate counter replay plus the below -25°C QR fallback. Other `SDMMACInputOffset` profiles intentionally fail closed until explicitly implemented.
- Package Tauri on the target Arch Linux/Windows workstation and test WebKit/WebView2, OS vault recovery, scanner/NFC reader, and real weighbridge CSV hardware flow.
- Run provider-level tests against the final Supabase, Resend, SendSMS.mn, Turnstile, Gemini, and BNB/opBNB accounts once `.env` is provided.
- Deploy the anchor contract, grant the configured relayer `ANCHOR_ROLE`, and verify four-confirmation/reorg behavior on the selected live testnet.

## Verification recorded in this workspace

- Rust fmt passed; workspace clippy (`-D warnings`) passed, with the final changed API and chain-anchor crates rechecked after the last edits. The clean `cargo test --workspace` run passed all 24 unit/doc test targets (built with debug symbols disabled to stay within the runner's disk limit).
- PostgreSQL 17 migrations `0001`–`0011` applied successfully to a fresh database; excluding `_sqlx_migrations`, `0` public tables lacked RLS, PUBLIC could execute `0` SECURITY DEFINER functions, and `0` foreign keys lacked a leading index.
- Fresh local runtime smoke passed: `/healthz`, one-time bootstrap, password login, `/auth/me`, logout, and post-logout refresh rejection (`401 INVALID_REFRESH_TOKEN`); revision lifecycle/immutability trigger probes also passed.
- Next.js lint, unit tests, and production build passed; npm audit reported `0` vulnerabilities.
- Flutter analyze and all tests passed. The fresh arm64 debug APK is preserved at `artifacts/mineraproof-arm64-debug.apk` (132,123,499 bytes; SHA-256 `10095e82355f35f5ce94737f9974820f1bbab089b6887ffc68f8f3aed4e42b32`).
- Parser tests passed (`5`), Solidity 0.8.30 compilation passed, and the client secret scan found no embedded server credential.

