# Context implementation audit

This is the evidence map for the v9.1 context. See [current implementation and gates](context/07_VERIFIED_IMPLEMENTATION_2026-12-01.md). “External gate” means code is present but completion depends on the `.env`, vendor account, target OS, or physical hardware that is outside this workspace.

| Context requirement | Status | Primary evidence |
|---|---|---|
| One backend and server-only secrets | Complete | `.env.example`, `backend/api-gateway`, BFF routes, client secret scan, fail-closed adapters |
| Nine backend modules | Complete | `trust-core`, `api-gateway`, `sync-service`, `audit-service`, `messenger-service`, `doc-parser`, `chain-anchor`, `database`, `ai-assistant` |
| Six-role RBAC plus public redaction | Complete | API guards, PostgreSQL RLS/views, role workbenches, RBAC unit tests |
| RFC 8785 + strict Ed25519 + AES-GCM AAD | Complete | `backend/trust-core`, TS/Dart canonicalizers, crypto tests |
| Offline lot creation and no silent LWW | Complete | Drift atomic transaction, signed genesis sync, idempotency, `parent_hash`, conflict records/admin resolution |
| Android Ed25519 signing | Best supported implementation; device gate | AndroidKeyStore exposes RSA/EC/XDH but not Ed25519 signing. The Ed25519 seed is encrypted by Keystore-backed secure storage and requires Strong Biometric for ordinary signing and once per GPS session; physical Redmi test remains. |
| `<200B` COSE Base45 QR | Complete | Deterministic CBOR/COSE `alg=-19`, size gates, RFC 9285 and tamper tests, rendered mobile QR |
| Passive NTAG 424 DNA SUN | Complete in software; hardware gate | Encrypted provisioning, NXP vector, CMAC/counter/lot binding, NFC parser; real programmed tag remains |
| Driver GPS online/offline | Checkpoint collection implemented; route approval pending | Android foreground service, 10s/25m policy, signed local-first checkpoints, FIFO drain. A mine polygon point does not approve transit. |
| Desktop passwordless mobile approval | Implemented; target-OS and phone validation pending | Local QR, 3-digit code, 60s server handshake, biometric mobile signature, single-use ticket, Stronghold session |
| Desktop weighbridge import | File → Map → Validate → Queue → Sync implemented | Tauri UI, saved column layouts, inline correction, row filters, error CSV, SQLite outbox and five-state sync |
| Public passport, PDF verifier, MapLibre | Implemented; device validation pending | Public DTO and signed anchored assay history, camera path, Web Worker verifier, MapLibre polygon |
| Zero raw JSON primary UX | Complete | Structured result cards; technical/EPCIS JSON only inside collapsed disclosure |
| Lab AI with human-in-the-loop | Complete; provider gate | PDF validation, Gemini schema extraction, draft hash/sign endpoints, no AI signing key |
| Cited compliance Q&A | Implemented; provider gate | Lot access check, minimal evidence flags, Gemini File Search, source titles and page numbers, insufficient-evidence response |
| I-REC, contracts, milestones, Export Gate | Implemented in part | Revision-bound V2 buyer signatures and assay report links; physical custody and GPS route approval pending |
| Seven-column immutable audit | Complete | Advisory-lock append, immutability triggers, verification/export and admin UI |
| Event-driven chain anchor/reorg | Not deployment-ready | Worker and contract exist; finalized receipt rollback conflicts with PostgreSQL revision trigger. On-chain void and live confirmation remain gates. |
| Resend/SendSMS/Turnstile | Complete adapters; provider gate | Server-only auth/notification adapters; live credentials intentionally absent |
| Supabase security/performance | Complete in schema; project gate | RLS, revokes, security-invoker views, FK/partial indexes; live project settings remain |

## Current non-code gates

1. Final `.env` values and remote provider accounts.
2. Redmi Note 12 Pro biometric/NFC/GPS/camera/background-behavior validation.
3. Real NTAG provisioning and cold-weather seal test.
4. Target Arch Linux/Windows Tauri packaging and optional weighbridge hardware.
5. BNB/opBNB testnet deployment and role grant.

No item in this section can be truthfully completed by substituting mock credentials, simulated hardware, or a fake live deployment.

## v9.1 comparison follow-up

The November 29 master ZIP has 56 documents. Before the implementation pass,
46 matched the workspace byte for byte. The other ten were Readme files with
local changes. The archive remains the requirements reference.

| Remaining work | Evidence or dependency |
|---|---|
| Desktop architecture | The frontend workspace builds the Tauri app into `desktop/dist` with local MapLibre assets. The archive's shared Next.js route export remains a separate architecture change because the web portal uses server-side session routes. |
| Desktop operator UX | Public concession map, five-state CSV sync, inline correction, search and keyboard shortcuts are implemented. Installer and physical-device interaction tests remain. |
| Assay review | The portal renders the selected PDF and its Gemini field boxes. An edited value or unit clears that field's citation before signing. Provider-side calibrated verification remains. |
| Messenger | Lot messages and escalation exist. Live Supabase Realtime subscriptions are still missing. |
| Cross-language QA | Rust, TypeScript and Dart use the same JCS and deterministic CBOR vectors in CI. The gateway's strict Rust Ed25519 verifier runs the pinned Wycheproof corpus. |
| Live compliance checks | Populate and configure the Gemini File Search corpus and exercise it with approved test data. The local test verifies response handling using a provider stub. |

## Build artifact

- Android arm64 debug APK: `artifacts/mineraproof-arm64-debug.apk`
- SHA-256: `759b069181264290749436385b4e50145580fe380bba0a9a0591c42977dec574`
