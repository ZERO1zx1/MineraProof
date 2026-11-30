# `mobile/lib/models/` — Drift SQLite Tables & Immutable Dart Models (v9.0)

## 1. `drift` SQLite Database (`drift: ^2.35.4` + `drift_flutter: ^0.3.1`)
- Opened via `driftDatabase(name: 'mineraproof_local', native: DriftNativeOptions(shareAcrossIsolates: true))` so foreground GPS/sync isolates and the UI isolate never hit `SQLITE_BUSY` locks. Do NOT add obsolete `sqlite3_flutter_libs`.
- **5 Local Tables:**
  1. `LocalLots`: `id TEXT PK`, `lotCode TEXT`, `mvLicense TEXT`, `netWeightT TEXT`, `sealUid TEXT`, `latestRev INT`, `effectiveRev INT`, `currHash TEXT`, `syncState TEXT` (`QUEUED_LOCAL | SYNCING | SYNCED_CHAIN | SYNC_CONFLICT`), `updatedAtUtc INT`.
  2. `SyncOutbox`: `idempotencyKey TEXT PK` (UUIDv7), `lotId TEXT`, `parentHash TEXT`, `canonicalJson TEXT`, `ed25519Sig TEXT`, `retryCount INT DEFAULT 0`, `lastError TEXT NULL`, `createdAtUtc INT`.
  3. `GpsCheckpoints`: `id TEXT PK`, `lotId TEXT`, `lat REAL`, `lon REAL`, `accuracyM REAL`, `recordedAtUtc INT`, `deviceSig TEXT`, `syncState TEXT` (`QUEUED_LOCAL | SYNCED_SERVER`).
  4. `CachedPassports`: `lotCode TEXT PK`, `effectiveRev INT`, `status TEXT`, `expectedPdfSha256 TEXT`, `cachedAtUtc INT`.
  5. `OfflineMessages`: `clientIdempotencyKey TEXT PK`, `lotId TEXT`, `revNum INT`, `bodyNfc TEXT`, `syncState TEXT`, `createdAtUtc INT`.

## 2. Wire & QR Models
- `CoseQrPayload`: Encodes/decodes Base45 (RFC 9285) ↔ COSE_Sign1 (`Tag 18`, `alg = -19` Ed25519 per RFC 9864, accept `-8` on verify) ↔ integer-keyed CBOR map `{1: lotCode, 2: mvLicense, 3: effectiveRev, 4: sha256Prefix16B, 5: issuedAtEpoch}` within **≤ 200 binary bytes** (≤ 300 Base45 chars).
- `RemoteAuthChallenge`: `{ fingerprint, nonce, desktopOs, desktopIp, matchCode3Digit, expiresAtUtc }`.
- **Decimal Rule:** All numeric quantities (`netWeightT`, `cuGradePct`, `moisturePct`) are Dart `String`s to match Rust/TS RFC 8785 JCS.
