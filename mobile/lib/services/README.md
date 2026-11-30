# `mobile/lib/services/` — Hardware, GPS, NFC, QR, Sync & API Services (v9.0)

## 1. `api_service.dart`
- Native `dio` / `dart:io` HTTP client connecting to `AppConfig.apiBaseUrl`.
- Attaches `Authorization: Bearer <jwt>` (read from `KeystoreVault`), `Idempotency-Key` (UUIDv7), and handles `401` token refresh, `409 SYNC_CONFLICT`, and offline socket timeouts cleanly.

## 2. `sync_service.dart`
- Listens to connectivity transitions and drains `SyncOutbox`, `GpsCheckpoints`, and `OfflineMessages` in FIFO order via `POST /api/v1/sync/push` and `GET /api/v1/sync/pull`.
- On `200 OK`: updates `LocalLots.currHash` and marks rows `SYNCED_CHAIN`.
- On `409 SYNC_CONFLICT`: marks item `SYNC_CONFLICT`, preserves local delta + server head, and surfaces conflict badge in Sync Pill (never silently overwrites).

## 3. `gps_tracker_service.dart` (`geolocator: ^14.1.2`)
- Requests `ACCESS_COARSE_LOCATION` + `ACCESS_FINE_LOCATION` together; checks `Geolocator.getLocationAccuracy()` to warn if `reduced`.
- **Android 14 Rule:** Starts `ForegroundNotificationConfig(enableWakeLock: true)` (`FOREGROUND_SERVICE_LOCATION`) **strictly while Activity is visible**.
- Writes every fix (`distanceFilter: 25`, `intervalDuration: 10s`) to `drift` `GpsCheckpoints` first, then streams/uploads when online.

## 4. `nfc_service.dart` (`nfc_manager: ^4.4.0` + `nfc_manager_ndef`)
- Calls `NfcManager.instance.checkAvailability()` → `startSession(pollingOptions: {NfcPollingOption.iso14443})` using `NfcAdapter#enableReaderMode` (avoids Android 14 `PendingIntent` restrictions).
- Parses NTAG 424 DNA SUN dynamic URL (`uid`, `ctr`, `cmac`) and checks `NfcManagerAndroid.instance.isEnabled`.

## 5. `scanner_service.dart` (`mobile_scanner: ^7.5.0`)
- Uses bundled offline ML Kit (`useUnbundled` NEVER set to `true`), `autoTorch: true`, `autoZoom: true`, and pauses/resumes CameraX via `WidgetsBindingObserver` on `AppLifecycleState.inactive` / `resumed`.

## 6. `desktop_auth_service.dart`
- Calls `POST /api/v1/auth/remote-auth` with scanned `<fingerprint>` → displays anti-phishing sheet → triggers `KeystoreVault` Class 3 fingerprint biometric Ed25519 signature over `(nonce || fingerprint || device_id || timestamp)` → posts to `/api/v1/auth/remote-finish`.
