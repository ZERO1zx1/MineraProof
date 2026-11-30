# 02 · 11/29 Багийн Архитектурын Түгжээ ба Хатуу Дүрмүүд (v9.0)

## 1. Түгжигдсэн Инженерчлэлийн Шийдвэрүүд
1. **Бүрэн Ажиллах Програм (Демо Mock Биш):** Анхны өгөгдлийн сан 100% хоосон эхэлнэ; `bootstrap_first_admin` RPC-ээр анхны `SECURITY_ADMIN` үүсгэнэ. Синтетик өгөгдөл зөвхөн `fixtures/` ба `tests/`-д байна.
2. **6 Дүрийн RBAC:** `MINE_OPERATOR`, `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN` + PII/үнэ нуусан `PUBLIC` паспорт.
3. **1 Hosting + Server-Side `.env`:** Бүх клиент 1 л `API_BASE_URL` руу холбогдоно; APK болон Desktop дотор 0 нууц түлхүүр (`apktool`/`strings` CI шалгалттай).
4. **Пассив Tag + Mobile GPS:** Батерейгүй NTAG 424 DNA + лазер `<200B` Base45 QR (COSE `alg=-19`); GPS зөвхөн Flutter APK дээр (онлайн синк + `drift` SQLite буфер).
5. **AI & OTP:** Gemini `3.5-flash-lite` + `4-hydrogen` (Dec 1, 2026 deprecation-safe; 0 локал GPU; AI хэзээ ч гарын үсэг зурахгүй), Resend (`smtp.resend.com:465`), SendSMS.mn (`+976`, ≤70 тэмдэгт кирилл OTP).

## 2. Хатуу Хориглосон Зүйлс
- `serde_jcs 0.1.0` (10.2% JCS алдаа), `ethers-rs` (deprecated), `gemini-2.5-flash` (Dec 1 deprecated), `EncryptedSharedPreferences` (Flutter v11-д устсан), `pg_advisory_lock` (Supavisor дээр эвдэрдэг), гадаад сүлжээний нэмэлт тоног төхөөрөмжийн интеграци.
- Үндсэн дэлгэц дээр raw `{ }` JSON харуулахгүй; `[Raw EPCIS Proof]` зөвхөн далд drawer-т байна.

## 3. Багийн Үүргийн Хуваарилалт (2–3 Хүн)
- **Хөгжүүлэгч 1 (Backend + Crypto + Chain):** Rust `trust-core`, `api-gateway`, Supabase DDL/RLS/triggers, `chain-anchor` (`alloy` + Solidity), `ai-assistant`.
- **Хөгжүүлэгч 2 (Web + Desktop + Mobile):** Next.js Web (Verifier, MapLibre, Diff, Export Gate), Tauri v2 Desktop (Stronghold, CSV, 60s QR), Flutter Android APK (Redmi Note 12 Pro).
- **Хамтарсан QA & Pitch:** Cross-language JCS/CBOR/Wycheproof тест, `SEC-PDF-01`..`SEC-SYNC-01`, `scrcpy` + `adb reverse` бэлтгэл, 10 мин илтгэлийн сургуулилт.
