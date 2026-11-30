# 05 · Бүх Талын Аюулгүй Байдал ба 2026–2027 Зохицуулалтын Нийцэл (v8.0)

## 1. Аюулгүй Байдлын 8 Үндсэн Хамгаалалт
1. **Түлхүүр ба `.env` Тусгаарлалт:** Бүх API нууц (`RESEND`, `SENDSMS`, `GEMINI`, `SUPABASE_SECRET_KEY`, `KMS_KEK_SECRET`) зөвхөн сервер дээр; APK/Desktop дотор 0 нууц түлхүүр (`apktool`/`strings` CI шалгалттай).
2. **Криптограф Хатуу Стандарт:** `ed25519-dalek` `verify_strict()`, `@noble/ed25519` `zip215: false`, `serde_json_canonicalizer` (RFC 8785), `cbor2::KeyOrder::Bytewise` (RFC 8949 §4.2.1), `argon2` inside `tokio::task::spawn_blocking`.
3. **Off-Chain Нууцлал:** Per-revision 256-бит DEK `AES-256-GCM` + JCS AAD; on-chain зөвхөн plaintext SHA-256 commitment (IEA 2026-ийн 46% нууцлалын саадыг шийднэ).
4. **AI Түлхүүрээс Тусгаарлах:** `ai-assistant` нь Ed25519 болон KMS түлхүүрт огт хүрэхгүй; хүний баталгаа нь canonical JSON-ийн SHA-256 hash-тай уягдана.
5. **Өгөгдлийн Сангийн Халдашгүй Байдал:** `audit_logs` дээр `REVOKE UPDATE/DELETE/TRUNCATE` + blocking trigger + `pg_advisory_xact_lock` + 6 дүрийн RLS (`WITH (security_invoker = true)`) + `bootstrap_first_admin`.
6. **Нэвтрэлт ба OTP Хамгаалалт:** Desktop 60s нэг удаагийн QR/NFC challenge (anti-quishing OS/IP + 3 оронтой код), Resend `{{ .Token }}` (link tracking OFF), SendSMS.mn `+976[689]` geo-allowlist + 5-min TTL + max-3-attempt + Turnstile.
7. **BOPLA / BOLA / BFLA Хамгаалалт:** `DRIVER` арилжааны үнэ уншихгүй; `PUBLIC` жолоочийн PII уншихгүй (`SEC-RBAC-01/02`).
8. **PDF Shadow Attack Хамгаалалт:** Raw SHA-256 + `%%EOF` / `ByteRange` шалгалт (`SEC-PDF-01`).

## 2. Зохицуулалтын Нийцэл (2026–2027)
- **RMI EMRT 2.11 (2026-04-17):** Зэс, лити, кобальт, никель, бал чулуу, гялтгануур.
- **EU Battery Passport (2027-02-18):** 71 өгөгдлийн цэг (46 EV / 49 LMT / 31 Industrial заавал; 8 хойшлогдсон), ISO/IEC 15459 QR.
- **EU CBAM (2026) & Монгол IFRS S2 (2028):** Q3 2026 €82.32/tCO2e, default торгууль +10%/+20%/+30% (~19% хэмнэлт); Монголын 2.6% ESG програм дутмагшлыг нөхнө.
