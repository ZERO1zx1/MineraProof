# `mobile/lib/features/` — End-to-End Mobile Workflows (v9.0)

## 1. `features/auth/` (Login, OTP & Keystore Provisioning)
- Supports Gmail / `+976` 8-digit phone + Password OR 6-digit OTP (Resend / SendSMS.mn via backend API).
- On first login on Redmi Note 12 Pro, generates a 32-byte Ed25519 seed inside `KeystoreVault` (biometric-bound) and registers the public key with `POST /api/v1/users/device-key`.

## 2. `features/mine_dispatch/` (`MINE_OPERATOR` — 1-Handed 3-Step Flow)
1. **Capture:** Select `MV-` license, enter tonnage (`String`), scan physical NTAG 424 DNA / QR seal, attach live GPS fix.
2. **Verify:** Review summary sheet in ≥18 sp bold text (zero typing).
3. **Sign & Seal:** Tap bottom `64 dp` `Sign & Seal` CTA → Class 3 fingerprint prompt → `Ed25519` signs RFC 8785 JCS payload → atomic write to `drift` SQLite `LocalLots` + `SyncOutbox` → display `<200B` Base45 QR.

## 3. `features/driver_haul/` (`DRIVER` — Isolated Haul Workflow)
- Fetches only lots assigned to `driver_user_id` (**zero commercial price fields**).
- Driver scans NTAG 424 DNA / QR seal at pickup & border checkpoints; `GpsTrackerService` logs signed route checkpoints locally and streams live when 4G is available.

## 4. `features/offline_verifier/` (0 Mbps Cryptographic Verification)
- Scans `<200B` Base45 COSE_Sign1 (`alg=-19`/`-8`) QR or taps NTAG 424 DNA NFC tag.
- Verifies Ed25519 signature offline against cached org public keys; clearly distinguishes `VERIFIED (OFFLINE — Revocation check requires online sync)` vs. `TAMPERED / INVALID SIGNATURE`.

## 5. `features/desktop_login_approval/` & `features/sync_queue/`
- Scans Desktop 60s QR (or taps NFC) → verifies OS/IP + **3-digit match code** → biometric approve/deny.
- `sync_queue` shows per-row `QUEUED_LOCAL` / `SYNCED_CHAIN` / `SYNC_CONFLICT` chips with manual retry.
