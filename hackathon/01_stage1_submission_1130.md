# 01 · Stage 1 Бүртгэлийн Бүрэн Заавар (2026-11-30 23:59 · v9.0)

## 1. Attendee App Талбарууд (Шууд Хуулах)
- **Багийн нэр:** `ERROR 404`
- **Төслийн нэр:** `MineraProof`
- **Чиглэл (Checkboxes):** `Түүхий эдийн худалдаа` + `Өөрийн сэдэв`
- **PDF Хавсралт:** `MineraProof_UBHack2026_OnePage_Proposal.pdf` (1 нүүр A4, ≤20 MB).

## 2. Товч Тайлбар (Монгол)
MineraProof нь Монголын $7.62B (42.7%) зэс болон критикал минералын экспортын багц бүрийг (`LOT-ID → SAMPLE-ID → REPORT-ID + REV`) уурхай (АМГТГ `MV-` + GeoJSON), сэргээгдэх эрчим хүч (OLOLT I-REC), ISO 17025 лабораторийн гурвалсан `Ed25519` гарын үсгээр баталгаажуулж, off-chain `AES-256-GCM` шифрлэлт + event-driven on-chain `SHA-256` hash-аар хамгаалдаг оффлайн-тэргүүн RWA паспорт юм. Пассив NTAG 424 DNA NFC + лазер `<200B` Base45 QR (Flutter APK), 1 байтын WebCrypto PDF шалгагч, Gemini `3.5-flash-lite`/`4-hydrogen` AI PDF задлагч (хүний баталгаажуулалттай), Tauri v2 Desktop (60s QR/NFC нууц үггүй нэвтрэлт) болон Resend/SendSMS.mn OTP-тэй.

## 3. Proposal Summary (English)
MineraProof is an offline-first Critical Minerals & Carbon Passport (RWA) for Mongolia's $7.62B copper concentrate exports. It cryptographically binds each lot (`LOT → SAMPLE → REPORT + REV`) across three independent Ed25519 signers (Mine + OLOLT I-REC + ISO/IEC 17025 Lab), encrypting commercial contracts off-chain via AES-256-GCM and anchoring only SHA-256 hashes and `effective_revision` states on-chain. Built on a 9-module Rust/Supabase backend, Gemini 3.5/4 HITL PDF parser, Next.js Web (1-byte WebCrypto verifier), Tauri v2 Desktop (60s QR/NFC login), and Flutter Android APK with passive NTAG 424 DNA + `<200B` COSE (`alg=-19`) QR.

## 4. Илгээхийн Өмнөх 4 Шалгалт
1. PDF яг 1 нүүр A4, ≤20 MB, кирилл үсэг гажиггүй эсэхийг нээж шалгах.
2. 4 асуулт (асуудал/хэрэглэгч, RWA/өгөгдөл, блокчейн үүрэг, финалын демо/KPI) бүгд тодорхой орсон эсэхийг нягтлах.
3. Track checkbox дээр `Түүхий эдийн худалдаа` + `Өөрийн сэдэв` хоёулаа сонгогдсон эсэхийг шалгах.
4. Илгээсний дараа зохион байгуулагчаас 12/03 ба 12/04-ний хуваарийн зөрүүг тодруулах.
