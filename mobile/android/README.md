# `mobile/` — Flutter/Dart Android APK (Redmi Note 12 Pro · API 34 · Pool 8 · v7.0)

## 1. Verified 2026 Flutter Package Matrix (Android 14 / `arm64-v8a`)
- **Build:** `flutter build apk --split-per-abi` (`app-arm64-v8a-release.apk`), `minSdk >= 24`, `compileSdk >= 35`, `android:allowBackup="false"` (prevents Keystore unwrap crashes on restore).
- **Local DB:** `drift: ^2.35.4` + `drift_flutter: ^0.3.1` (`shareAcrossIsolates: true`; DO NOT add obsolete `sqlite3_flutter_libs`) ([drift](https://pub.dev/packages/drift)).
- **Keystore & Biometrics:** `flutter_secure_storage: ^11.2.0` — **`EncryptedSharedPreferences` was REMOVED in v11!** Use `AndroidOptions.biometric(enforceBiometrics: true, biometricType: AndroidBiometricType.strongBiometricOnly, requireBiometricsPerOperation: true)` + `USE_BIOMETRIC` permission to protect the 32-byte Ed25519 seed with Redmi's side fingerprint sensor ([flutter_secure_storage](https://pub.dev/packages/flutter_secure_storage)).
- **Crypto:** `cryptography: ^2.9.0` (pure-Dart `Ed25519()` + `Sha256().newHashSink()`; zeroize seed reference immediately after signing).
- **Offline QR & NFC:** `mobile_scanner: ^7.5.0` (bundled ML Kit offline — NEVER set `useUnbundled=true`; enable `autoTorch` & `autoZoom`, pause on `AppLifecycleState.inactive`); `nfc_manager: ^4.4.0` (`checkAvailability()` + `enableReaderMode`, avoids Android 14 `PendingIntent` issues) ([mobile_scanner](https://pub.dev/packages/mobile_scanner); [nfc_manager](https://pub.dev/packages/nfc_manager)).
- **Driver GPS:** `geolocator: ^14.1.2` (`ACCESS_FINE_LOCATION` + `FOREGROUND_SERVICE_LOCATION`, MUST start foreground service while Activity is visible). Write every fix to local `drift` SQLite first, stream/batch-upload when online.
  - **HyperOS Provisioning Checklist (Mandatory):** (1) Battery → *No restrictions*, (2) *Background autostart* ON, (3) Lock app with **padlock** in Recents tray ([DontKillMyApp Xiaomi](https://dontkillmyapp.com/xiaomi)).

## 2. Industrial Field & Driver Mobile UI/UX
- **Glove-Friendly Touch Targets:** Primary CTAs (`Scan QR / Tap NFC`, `Sign & Seal`, `Approve Login`) sized **56–64 dp** height in the **bottom 40% thumb zone** with **≥12–16 dp** spacing; top 60% reserved for read-only telemetry ([Material Design 3](https://m3.material.io/foundations/designing/structure)).
- **Sunlight Outdoor Mode:** High-contrast light theme (`#FFFFFF` canvas, `#000000` ink, 2 dp solid borders, ≥4.5:1 text) leveraging Redmi's 900-nit AMOLED without dark-screen glare.
- **Persistent Sync Pill & Per-Row Chips:** Top bar shows `Synced • 0 pending` | `Offline • N queued` | `N failed • Retry`; each lot row shows `QUEUED_LOCAL` vs `SYNCED_CHAIN`.
- **Desktop QR Login Approval Sheet:** Shows workstation/browser, IP, **3-digit match code**, 60s countdown, and biometric-gated `Approve with Fingerprint` (56dp) vs `Deny`.

## 3. Live Stage Demo (`scrcpy` + `adb reverse` on Arch Linux)
- Enable BOTH `USB debugging` AND **`USB debugging (Security settings)`** on Redmi Note 12 Pro HyperOS, then **reboot phone** ([scrcpy](https://github.com/Genymobile/scrcpy)).
- Launch command: `adb wait-for-device && adb reverse tcp:8080 tcp:8080 && scrcpy --stay-awake --max-size=1920 --max-fps=60 --video-codec=h265 --no-audio --always-on-top` (never pass `--turn-screen-off` so presenter can scan QR/NFC live).
