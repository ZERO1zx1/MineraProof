# MineraProof Android client

Flutter 3.50 / Android client for Mine Operators, Drivers, and Customs Buyers. It contains no server secret.

## Implemented flows

- Email/phone password login and biometric-bound per-device registration.
- Ed25519 with its seed encrypted by Android Keystore-backed secure storage and Strong Biometric required for every key read/sign operation. AndroidKeyStore itself does not expose Ed25519 signing handles.
- Atomic Drift offline lot + mutation queue, signed genesis sync, preserved conflicts, GPS/message FIFO queues.
- Deterministic CBOR COSE_Sign1 (`alg=-19`) Base45 QR with a 200-byte binary limit.
- QR public passport and Desktop remote-login scan, local 3-digit confirmation, and biometric approval.
- NTAG 424 DNA NDEF/SUN scan and backend CMAC verification.
- Android foreground GPS tracking at 10 seconds / 25 metres with local-first signed checkpoints.

## Build

Only public values are accepted:

```bash
flutter pub get
dart run build_runner build --delete-conflicting-outputs
flutter analyze
flutter test
flutter build apk --release --target-platform android-arm64 \
  --dart-define=API_BASE_URL=https://api.example.mn
```

Production release signing is injected by the build environment. The checked-in Android configuration uses the debug keystore only for installable development builds.

Physical-device validation still requires Android 14, an enrolled Class 3 biometric, NFC, camera, and location permission on the target Redmi Note 12 Pro.


## Бодит утсанд APK бэлдэх

- CI-ийн `mineraproof-arm64-debug` нь build шалгах APK. Бодит утсанд
  ажиллуулах APK-д утаснаас хүрдэг HTTPS API хаяг өгнө. Эмуляторын
  `10.0.2.2` хаяг бодит утсан дээр ажиллахгүй. Апп HTTP зөвшөөрөхгүй.
- `mobile/` дотроос доорх командыг зөв HTTPS хаягаараа ажиллуул.
  `adb install` хийхээс өмнө APK-ийн SHA-256-г тэмдэглэ. Android 9
  (API 28) ба түүнээс дээш.

  ```bash
  flutter build apk --debug --target-platform android-arm64 \
    --dart-define=API_BASE_URL=https://api.example.mn
  ```

- Release APK/AAB нь `ANDROID_RELEASE_STORE_FILE`,
  `ANDROID_RELEASE_STORE_PASSWORD`, `ANDROID_RELEASE_KEY_ALIAS`,
  `ANDROID_RELEASE_KEY_PASSWORD` болон ил тод HTTPS origin шаарддаг.
  Build машинд эзэмшигчийн зөвшөөрсөн гарын үсгийн түлхүүрийг аюулгүй
  оруулна. Түлхүүрийг чат, Git, APK artifact-д хавсаргахгүй. Debug
  түлхүүрээр зурсан APK-г release гэж бүү түгээ.
- [Жолоочийн GPS туршилт](../docs/DRIVER_GPS_MN.md): зөвшөөрөл, төхөөрөмжийн
  бүртгэл, оноосон ачилт, офлайн дараалал, дахин холболт, Android дэлгэц
  түгжих, NFC-г тус тус бодит утсаар шалгана.
