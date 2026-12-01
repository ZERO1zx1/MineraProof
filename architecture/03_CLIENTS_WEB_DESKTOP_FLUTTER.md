# 03 · 3 Клиентийн архитектур ба Hosting Логик (v6.0)

## 0. Нэгдсэн Hosting ба `.env` дүрэм
* **1 л Backend API + DB host хийнэ** (Vercel + Supabase эсвэл локал Arch Linux). Бүх `.env` түлхүүр (`RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `SENDSMS_MN_TOKEN`, `GEMINI_API_KEY`, DB/Chain secrets) зөвхөн сервер дээр байна.
* **APK ба Desktop дотор нууц `.env` ХЭЗЭЭ Ч хийхгүй** — зөвхөн `API_BASE_URL` болон нэвтэрсний дараах JWT токен байна.

## 1. `mobile/` — Flutter / Dart (Android APK)
* **Зорилтот төхөөрөмж:** Redmi Note 12 Pro (`arm64-v8a`, `minSdk 24`, `targetSdk 34` / HyperOS Android 14).
* **Үндсэн сангууд:** `sqflite`/`drift` (SQLite), `flutter_secure_storage` (Android Keystore нь програмын Ed25519 seed хадгалалтыг хамгаална), `cryptography`, `mobile_scanner` (QR), `nfc_manager` (пассив NFC шошго), `geolocator` (GPS).
* **Онлайн vs. Оффлайн:** Анхны нэвтрэлт/OTP (Resend & SendSMS.mn), live GPS дамжуулалт, Desktop QR/NFC нэвтрэлт батлах, AI Assistant нь **онлайн** үед ажиллана. Нэгэнт нэвтэрсэн бол оффлайн үед багц үүсгэх, Ed25519 гарын үсэг зурах, `<200B` QR шалгах, SQLite дараалалд GPS/багц хадгалаад сүлжээ ормогц синк хийнэ.
* **Тайзны демо (`scrcpy` + `adb reverse`):** USB кабелиар Arch Linux-т залгаж `scrcpy`-аар дэлгэц хуваалцана; Wi-Fi унасан тохиолдолд `adb reverse tcp:8080 tcp:8080` хийж локал сервер рүү шууд холбоно.

## 2. `frontend/` — Энгийн стандарт Next.js / React (TypeScript on Vercel)
* `src/app/` (`/mine`, `/driver`, `/energy`, `/lab`, `/admin`, `/passport/[lotId]`, `/verify`), `src/components/`, `src/features/`, `src/lib/`, `src/hooks/`, `src/types/`.
* **Zero Raw JSON:** Үндсэн дэлгэц хүний хэл + хүснэгт + PDF; `[Raw EPCIS Proof]` зөвхөн далд товчоор нээгдэнэ.

## 3. `desktop/` — Нимгэн Tauri v2 бүрхүүл
* `frontend/desktop`-ийн тусдаа UI-г оффис/пүүний PC дээр ажиллуулна (`tauri-plugin-sql` + `tauri-plugin-stronghold`).
* **Хоёр горимын нэвтрэлт:** (1) Дундын PC дээр Mobile App-аар 60s QR/NFC challenge баталгаажуулж нууц үггүй нэвтрэх, (2) Бүртгэлтэй Gmail/утасны дугаар + нууц үг (+ Resend/SendSMS.mn OTP).
