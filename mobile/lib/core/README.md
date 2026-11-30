# `mobile/lib/core/` — Flutter Config, Industrial Theme, Cross-Language Crypto & Keystore (v9.0)

## 1. `app_config.dart` (Zero-Secret Build Hygiene)
- Contains ONLY `API_BASE_URL` (cloud `https://...` or USB stage `http://127.0.0.1:8080` via `adb reverse tcp:8080 tcp:8080`) and `SUPABASE_PUBLISHABLE_KEY` (`sb_publishable_...`).
- **HARD RULE:** NEVER bundle `RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `GEMINI_API_KEY`, or `SUPABASE_SECRET_KEY` via `--dart-define`, `flutter_dotenv`, or `envied` (all extractable via `apktool` / `strings` / Frida).

## 2. `industrial_theme.dart` (Outdoor Sunlight + Glove Ergonomics)
- **Sunlight Outdoor Light Mode (Default in Field):** `#FFFFFF` canvas, `#000000` / `#111827` ink, solid `2 dp` `#111827` borders (no subtle drop shadows that wash out on Redmi Note 12 Pro's 900-nit AMOLED under Gobi sun), WCAG 2.2 `>= 4.5:1` text and `>= 3:1` borders.
- **Touch Target Floor:** All primary CTAs (`56–64 dp` height), minimum `48 × 48 dp` for secondary controls, `>= 12–16 dp` spacing, never `VisualDensity.compact`.
- **Typography:** `fontFeatures: [FontFeature.tabularFigures()]` on all weights, coordinates, timestamps, and queue counters.

## 3. `mineraproof_crypto.dart` (Bit-for-Bit Parity with Rust & TS)
- **RFC 8785 JCS:** `json_canonicalizer: ^1.1.0` (`allowInvalidUnicode: false`; NEVER Google's `canonical_json`). Rejects lossy `>2^53` ints and lone surrogates.
- **Deterministic CBOR:** `c2pa_codec` (RFC 8949 §4.2.1 bytewise key sorting — NEVER RFC 7049 length-first encoders).
- **Ed25519 + SHA-256:** `cryptography: ^2.9.0` pure-Dart `Ed25519()` + `Sha256().newHashSink()` (avoids Apple CryptoKit non-determinism and Android native fallback issues). Domain prefix `b"MineraProof-Passport-v1:"`.
- **Unicode NFC:** Normalize all Mongolian Cyrillic inputs to NFC before canonicalization.

## 4. `keystore_vault.dart` (`flutter_secure_storage: ^11.2.0`)
- **`EncryptedSharedPreferences` was REMOVED in v11.0.0.**
- Store the 32-byte Ed25519 private seed using `AndroidOptions.biometric(enforceBiometrics: true, biometricType: AndroidBiometricType.strongBiometricOnly, requireBiometricsPerOperation: true)` + `android:allowBackup="false"` in `AndroidManifest.xml`.
- Unwrap seed only on Class 3 side-fingerprint auth, sign payload in memory, and immediately overwrite/zero the seed buffer.
