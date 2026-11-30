# `frontend/src/app/` — Next.js App Router Routes & Access Boundaries (v8.0)

## 1. Route Map & RBAC Guards
- `/` — Enterprise Public Landing + Instant Passport Lookup (`LOT-ID` / QR) — **full 7-section UI/UX spec in [`LANDING_PAGE_SPEC.md`](./LANDING_PAGE_SPEC.md)**
- `/login` — Dual-Mode Login (Registered Gmail/Phone + Password, OTP via Resend/SendSMS.mn, plus Tauri Desktop 60s QR/NFC login view)
- `/passport/[lotId]` — **Public Passport (Zero Login):** Shows `effective_revision`, Verified/Voided badge, MRPAMA `MV-` polygon map, I-REC carbon badge, and hidden `[Raw EPCIS Proof]` drawer. **Zero driver PII or commercial prices.**
- `/verify` — **Client-Side 1-Byte PDF Tamper Verifier** (zero-upload WebCrypto SHA-256 Worker)
- `/mine` (`MINE_OPERATOR`) — Lot creation, seal assignment, dispatch log, weighbridge CSV import
- `/driver` (`DRIVER`) — Driver's own profile, assigned lots, seal scan handoffs, GPS route history (commercial prices strictly absent)
- `/energy` (`ENERGY_PROVIDER`) — OLOLT I-REC / PPA attachment & Ed25519 signing
- `/lab` (`LAB_AUDITOR`) — Assay PDF upload, Screen 17 Gemini HITL extraction review (`box_2d` highlights), 2-column Revision Diff (`Rev.0 → Rev.1`)
- `/buyer` (`CUSTOMS_BUYER`) — Export Decision Gate (`[✓] APPROVE` / `[⏸] HOLD` / `[✕] BLOCK`), EMRT 2.11 / Battery Passport export, Compliance RAG Q&A
- `/admin` (`SECURITY_ADMIN`) — Org & DID Key Management (Screen 16), 7-column Hash-Chained Audit Log, Sync Conflict resolution, Notification Center (Screen 18)

## 2. Next.js v16 BFF & Static Export Compatibility
- Use `proxy.ts` (Next.js v16 rename of `middleware.ts`) for Web CORS allowlisting and session routing; always re-verify JWT inside Route Handlers.
- For shared Tauri v2 Desktop builds, keep pages compatible with `output: 'export'` + `images: { unoptimized: true }` and guard desktop-only IPC behind `isTauri()`.
