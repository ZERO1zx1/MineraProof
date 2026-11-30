# `frontend/src/lib/` — Platform Adapters, Cross-Language Crypto & API Wiring (v9.0)

## 1. `api-client.ts` (Unified Single-Backend Client)
- Reads only `NEXT_PUBLIC_API_BASE_URL`, `NEXT_PUBLIC_TURNSTILE_SITE_KEY`, and `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` (`sb_publishable_...`). **ZERO server secrets.**
- Automatically selects transport: standard browser `fetch` on Web vs. `@tauri-apps/plugin-http` Rust-side `fetch` when `isTauri()` is `true` (eliminating WebView CORS issues on Linux/Windows).
- Injects `Authorization: Bearer <jwt>`, `Idempotency-Key` (UUIDv7 on mutating requests), and standardized error parser (`401`, `403`, `409 SYNC_CONFLICT`, `422`, `423`, `429`).

## 2. `crypto-jcs.ts` (Deterministic Cross-Language Crypto)
- **RFC 8785 JCS:** Uses `canonicalize` or `json-canonicalize` (`strictUndefined: true`). Must match Rust `serde_json_canonicalizer` and Dart `json_canonicalizer` bit-for-bit.
- **Unicode NFC Helper:** Normalizes all Mongolian Cyrillic form inputs (`str.normalize('NFC')`) before building any signable payload.
- **Ed25519 Strict Verification:** Uses `@noble/ed25519` with **`zip215: false`** (strict RFC 8032 scalar & small-order checks matching Rust `verify_strict()`).
- **Hex Helper:** Uses `Uint8Array.prototype.toHex()` with `Array.from(...).map(b => b.toString(16).padStart(2, '0')).join('')` fallback.

## 3. `cbor-qr.ts` (Compact `<200B` Offline QR Codec)
- Decodes **Base45 (RFC 9285)** → **COSE_Sign1 (RFC 9052)** → **Deterministic CBOR (RFC 8949 §4.2.1)** via `cborg` (`rfc8949EncodeOptions`).
- Accepts COSE `alg = -19` (RFC 9864 Ed25519) and legacy `-8` on verification.

## 4. `platform-adapter.ts` & `i18n.ts`
- `platform-adapter.ts`: Runtime `isTauri()` abstraction exposing `DatabaseAdapter` (`@tauri-apps/plugin-sql` vs. IndexedDB), `SecretStoreAdapter` (`@tauri-apps/plugin-stronghold` vs. session memory), and `ScaleReaderAdapter` (`tauri-plugin-serialplugin`).
- `i18n.ts`: Mongolian (`mn`) and English (`en`) UI copy enforcing Zero Raw JSON on all primary views.
