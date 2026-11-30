# `frontend/src/features/` — Complete Feature Modules, State Machines & Wiring (v9.0)

## 1. `features/auth/` (Dual-Mode Auth + OTP)
- **Views:** Email/Phone + Password tab, 6-Digit OTP tab (Resend Gmail / SendSMS.mn `+976`), and Tauri Desktop 60s QR/NFC login view.
- **OTP State Machine:** `IDLE` → `TURNSTILE_VERIFIED` → `OTP_SENT (300s timer, 60s resend cooldown)` → `VERIFYING` → `AUTHENTICATED` | `LOCKED_3_ATTEMPTS (423)`.
- **Desktop QR State Machine:** Opens `wss://.../api/v1/auth/remote-ws` (SSE fallback), shows QR (`mineraproof://ra/<fingerprint>`) + **3-digit match code** + `60s` countdown + `pending_ticket` user preview → receives `pending_login{ticket}` → exchanges via `POST /remote-login` → saves session in Stronghold.

## 2. `features/verifier/` (Client-Side 1-Byte PDF Tamper Verifier)
- **Zero-Upload Guarantee:** Runs `File.arrayBuffer()` + `crypto.subtle.digest('SHA-256', buf)` strictly inside a **Web Worker**. Guards `window.isSecureContext && crypto?.subtle`, `%PDF-` magic bytes, and `<= 250 MB` limit.
- **States:**
  - `VERIFIED` (Green + Shield): Computed SHA-256 === registry `effective_revision` hash AND status != `VOIDED`.
  - `TAMPERED` (Crimson + Octagon): Computed SHA-256 !== expected hash (displays stacked 64-char monospace diff, locks Export Gate `APPROVE`, offers `Log Tamper Incident`).
  - `VOIDED` (Amber/Slate Stripe + Ban): Computed SHA-256 === historical hash, but certificate was superseded/revoked (`"Bytes match Rev.0, superseded by Rev.1"`).

## 3. `features/passport/` (Public Passport & 2-Column Revision Diff)
- Public view (`/passport/[lotId]`) fetches `GET /api/v1/public/passport/:lotCode` (no login, zero driver PII, zero commercial price).
- **2-Column Diff (`Rev.0 → Rev.1`):** Aligned rows with `"Show changed fields only"` toggle, `−` (removed/strikethrough), `+` (added), `~` (modified delta in `tabular-nums`), and truncated SHA-256 headers with copy button.
- Hidden `[Raw EPCIS Proof]` drawer toggles GS1 EPCIS 2.0 JSON-LD only on explicit click.

## 4. `features/map/` (Vanilla MapLibre GL JS v6)
- `'use client'` component holding `mapRef = useRef<Map | null>(null)` inside `useEffect` with `return () => { map.remove(); mapRef.current = null; }` (avoids React 19 StrictMode crashes seen in `react-map-gl`).
- Calls `setWorkerUrl(new URL('maplibre-gl/dist/maplibre-gl-worker.mjs', import.meta.url).toString())` and imports `maplibre-gl/dist/maplibre-gl.css`.
- Centers Ömnögovi at `[104.25, 43.0]` (`[lon, lat]`), stacking `fill`+`line` concessions → `LineString` routes → WebGL `circle` checkpoints.

## 5. `features/lab-hitl/` (Screen 17 Gemini PDF Parser Review)
- Left pane: rendered PDF page with normalized `box_2d` `[y0, x0, y1, x1]` (`[0, 1000]` descaled) citation boxes.
- Right pane: extracted fields with deterministic amber warning badges (mass balance, `<` MDL, missing `MNAS TL09`). Editing any field clears the AI badge and marks `user-confirmed`. Final `Sign & Certify` binds the auditor's Ed25519 signature to the exact `SHA-256(JCS(approved_json))`.

## 6. `features/export-gate/`, `features/audit/` & `features/weighbridge/`
- **Export Gate (Screen 25):** Asymmetric friction (`[✓] APPROVE` requires pre-flight checklist + modal; `[⏸] HOLD` opens structured reason dropdown; `[✕] BLOCK` high-contrast danger + mandatory note).
- **Audit Table:** TanStack Table + Virtual, sticky headers, 7 columns (`Seq #`, `UTC`, `Actor & Role`, `Action`, `Lot & Rev`, `Prev→Curr Hash`, `Chain Status`).
- **Weighbridge CSV (Desktop):** 4-stage pipeline (`File → Map → Validate → Submit`), error row highlighting, partial import, downloadable error CSV.
