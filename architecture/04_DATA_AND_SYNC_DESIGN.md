# 04 · End-to-End Өгөгдлийн Урсгал, Оффлайн Синк ба Зөрчил Шийдвэрлэх Протокол (v9.0)

## 1. Бүрэн Амьдралын Циклийн Өгөгдлийн Урсгал
1. **Талбайн Бүртгэл (`MINE_OPERATOR`, Flutter APK):**
   - Оператор `MV-` лиценз, жин (`String`), пассив NTAG 424 DNA / QR лацны UID, live GPS-ийг бүртгэнэ.
   - Текстийг Unicode NFC болгон хэвшүүлж, `json_canonicalizer` (RFC 8785 JCS) → `SHA-256` → Android Keystore Class 3 хурууны хээтэй `Ed25519` гарын үсэг зурна.
   - `drift` SQLite `LocalLots` + `SyncOutbox` (UUIDv7 `idempotency_key` + `parent_hash`) нэг atomic transaction-д бичигдэж, `<200B` COSE_Sign1 (`alg=-19`) Base45 QR үүснэ.
2. **Тээвэрлэлт ба Маршрут (`DRIVER`, Flutter APK):**
   - Жолооч зөвхөн өөрт оноогдсон багцын лацыг уншуулж ачилтаа баталгаажуулна (`commercial_price_enc` огт харагдахгүй).
   - `geolocator` Android 14 Foreground Service 10 сек / 25 м тутамд GPS бичиж `drift` `GpsCheckpoints`-д хадгална; 4G ормогц сервер рүү синк хийнэ.
3. **Эрчим Хүч (`ENERGY_PROVIDER`, Web/Desktop):**
   - OLOLT I-REC гэрчилгээний ID, MWh, Scope 2 ялгарлыг (`0.7863 tCO2/MWh` харьцуулалттай) холбож `Ed25519` гарын үсэг зурна.
4. **Лабораторийн Баталгаажуулалт (`LAB_AUDITOR`, Web/Desktop + Gemini AI):**
   - `doc-parser` PDF-ийн `%PDF-` ба `%%EOF` shadow-attack шалгалт хийж raw `SHA-256` бодно.
   - `ai-assistant` (`gemini-3.5-flash-lite`) `box_2d` талбаруудыг задална → аудитор Screen 17 дээр хянан засварлаж (`user-confirmed`), `SHA-256(JCS(approved_json))` дээр `Ed25519` гарын үсэг зурна.
5. **Off-Chain Шифрлэлт ба Event-Driven On-Chain Anchor:**
   - `trust-core` шинэ 256-бит DEK үүсгэж `AES-256-GCM` + JCS AAD-аар PDF/үнийг шифрлэнэ (KEK-ээр DEK-ээ орооно).
   - `chain-anchor` (`alloy`) зөвхөн `SHA-256(JCS(plaintext))` + `effective_revision`-ийг BNB Testnet/L2 `CarbonPassportAnchor`-д бичнэ.

## 2. Оффлайн Синк (`POST /api/v1/sync/push` & `GET /api/v1/sync/pull`)
- **Idempotency:** `INSERT INTO sync_idempotency (device_id, idempotency_key) ON CONFLICT DO NOTHING` — сүлжээ тасалдаад дахин илгээсэн ч давхар бичлэг 0%.
- **Optimistic Concurrency (`parent_hash`):** `SELECT curr_hash FROM lots WHERE id = $1 FOR UPDATE` → таарвал `200 OK`, зөрвөл LWW хийлгүй **`409 SYNC_CONFLICT`** буцаана.
- **5-State Sync UI:** `online` · `reconnecting` · `offline-local` · `resyncing (N/M)` · `error-needs-action`.
