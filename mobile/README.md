<div align="center">
<img width="1200" height="475" alt="GHBanner" src="https://ai.google.dev/static/site-assets/images/share-ais-513315318.png" />
</div>

# Run and deploy your AI Studio app

This contains everything you need to run your app locally.

View your app in AI Studio: https://ai.studio/apps/edf81770-b58f-4e02-9652-3dcee1182ad7

## Run Locally

**Prerequisites:**  [Android Studio](https://developer.android.com/studio)


1. Open Android Studio
2. Select **Open** and choose the directory containing this project
3. Allow Android Studio to fix any incompatibilities as it imports the project.
4. Create a file named `.env` in the project directory and set `GEMINI_API_KEY` in that file to your Gemini API key (see `.env.example` for an example)
5. Remove this line from the app's `build.gradle.kts` file: `signingConfig = signingConfigs.getByName("debugConfig")`
6. Run the app on an emulator or physical device
7. If you have already published your app in AI Studio, please [request upload key reset](https://support.google.com/googleplay/android-developer/answer/9842756#zippy=%2Crequest-an-upload-key-reset) in Google Play Console.

## Backend compatibility note

The QR approval flow is not yet compatible with the checked-in Axum backend:

- Axum verifies an Ed25519 signature over the byte sequence `jti || nonce(raw) || matchCode`.
- `MineraProofRepository.approveLoginChallenge` signs the UTF-8 string `"jti||nonce"` with an EC P-256 key (`StrongBoxKeyManager`, `SHA256withECDSA`) and omits the match code.
- The bind request sends the EC public key, while `/api/v1/mobile/bind` requires a 32-byte Ed25519 key. Android Keystore does not expose Ed25519 signing, so the phone needs a software Ed25519 key wrapped by the existing StrongBox AES key (or a backend protocol change) before end-to-end QR login can work.
- The Retrofit DTOs target an older API shape. Axum serializes sessions in camelCase (`accessToken`, `refreshToken`, `sessionId`) while the mobile models annotate snake_case fields, and `/mobile/bind` now returns `{passportId, cosePassportB64, session}` instead of `{passport_id, cert_cbor, access_token}`. The auth and bind DTOs must be regenerated against `backend/src/routes` before the Android client can talk to this server.

The web portal is wired to the checked-in Axum contract; the web README documents the remaining phone signature gap from the browser side.
