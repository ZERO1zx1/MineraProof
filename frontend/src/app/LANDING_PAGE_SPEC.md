# `/` — Public Landing & Instant Verification Portal Spec (v9.1 · Enterprise Industrial UI)

## 1. Design Direction & Visual System
- **Aesthetic Benchmark:** Linear / Stripe / Palantir Foundry industrial precision — high-contrast dark slate (`#0B0F17` canvas, `#121826` elevated cards, `#1E293B` hairlines), copper/amber primary accent (`#D97706` / `#F59E0B`), emerald verified state (`#10B981`), crimson tamper alert (`#EF4444`).
- **Typography:** `Inter` (headings/UI) + `JetBrains Mono` (Lot IDs, SHA-256 hashes, timestamps, contract refs) with `font-variant-numeric: tabular-nums`.
- **Accessibility & i18n:** Strict WCAG 2.2 AA (`>= 4.5:1` body contrast, `>= 3:1` UI borders/focus rings, status never encoded by color alone). First-class **MN (Mongolian Cyrillic, default) / EN** language toggle persisted in `localStorage`.
- **Zero Hardcoded Fake Data Rule:** Never render fake live lot counters or mock database stats on `/`. Macro industry context numbers must be clearly labeled as **2026 Industry Benchmarks** with source attribution, while the live verification bar queries the real `GET /api/v1/public/passport/:lotCode` endpoint (showing an empty/ready state on a fresh production database).

## 2. Page Section Architecture (7 Sections, Top-to-Bottom)

### Section 1: Sticky Top Navigation Bar (`64px`, glass backdrop)
- **Left:** `MineraProof` geometric wordmark + subtle `v1.0` badge.
- **Center Anchors:** `Шийдэл` (`#solution`), `Гэрээ ба 6 Дүр` (`#workflow`), `Аюулгүй байдал` (`#security`), `PDF Шалгах` (`/verify`).
- **Right Actions:** `MN | EN` switcher + Secondary button `Нэвтрэх` (`/login`) + Primary CTA `Паспорт шалгах` (focuses Hero lookup input).

### Section 2: Hero & Instant Passport Lookup Bar
- **Headline (H1):** `Оффлайн орчинд ажиллах Эрдэс ба Нүүрстөрөгчийн Криптограф Паспорт`
- **Subheadline:** Уурхайгаас хил хүртэлх багц бүрийг NTAG 424 DNA пассив NFC, `<200B` Ed25519 QR, худалдааны гэрээний гүйцэтгэл болон ISO 17025 / I-REC баталгаагаар холбоно.
- **Interactive Instant Lookup Widget (Centerpiece):**
  - Monospace search input (`MN-CU-2026-XXXX` эсвэл `MV-xxxxxx` оруулах) + `Шалгах` button → navigates to `/passport/[lotId]`.
  - Secondary inline action buttons: `QR камер уншуулах` (opens Web QR scanner modal) and `1-Byte PDF Tamper шалгах` (routes to `/verify`).
- **4 Verified 2026 Industry Benchmark Strip (Compact Monospace Metric Cards):**
  1. `$7.62B` — Монголын #1 экспорт зэсийн баяжмал (2026 оны 1–10 сар, 42.7% эзлэх хувь)
  2. `70%` — Хилийн бичиг баримт/лабын гацаанаас үүдэлтэй экспортын саатал эрсдэл
  3. `46%` — Уурхайн компаниудын #1 саад: арилжааны үнэ ба гэрээний нууцлал (IEA 2026)
  4. `2027-02-18` — EU Battery Passport (71 талбар) ба EU CBAM заавал мөрдөх хугацаа

### Section 3: Contract-Inside-Passport & 5-Stage Signing Chain (`#workflow`)
- **Visual Step Pipeline (Horizontal on Desktop, Vertical on Mobile):**
  1. `MINE_OPERATOR` — Багц үүсгэх, `MV-` лиценз, NTAG 424 DNA лац + `mine_sig`
  2. `DRIVER` — Маршрутын GPS checkpoint бүр дээр Keystore `device_sig` (үнэ харахгүй)
  3. `ENERGY_PROVIDER` — OLOLT I-REC / Scope 2 гэрчилгээ + `energy_sig`
  4. `LAB_AUDITOR` — ISO 17025 PDF + Gemini HITL хяналт + `lab_sig` → On-chain Anchor
  5. `CUSTOMS_BUYER` — 1-Byte PDF Tamper шалгалт + Export Decision Gate (`APPROVE`/`HOLD`/`BLOCK`) + `buyer_sig`
- **Interactive Privacy Split Toggle (`Гэрээний талууд юу харах вэ?` vs. `Жолооч / Олон нийт юу харах вэ?`):**
  - Demonstrates side-by-side how `lot_contracts.terms_enc` (AES-256-GCM commercial price & terms) is visible ONLY to authorized contract parties while `contract_milestones` completion status & cryptographic validity are provable without leaking commercial secrets.

### Section 4: 6-Role Ecosystem & Client Distribution Cards
- 6 structured cards (`MINE_OPERATOR`, `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN`) + 1 full-width banner for `PUBLIC (Zero-Login Scan)`.
- Each card displays: Role badge, Supported Clients (`Web` / `Desktop` / `Android APK`), Core Responsibility, and Explicit Privacy Boundary.

### Section 5: Security, Cryptography & Compliance Proof Grid (`#security`)
- **2×3 Technical Proof Grid** (every item concrete, zero buzzwords):
  1. **Zero-Secret Clients:** Бүх API/KMS түлхүүр зөвхөн сервер `.env` дээр; APK/Desktop дотор 0 нууц.
  2. **Strict Cross-Language Crypto:** RFC 8785 JCS + `ed25519-dalek` `verify_strict()` / `@noble/ed25519` (`zip215: false`) + RFC 9864 COSE `alg = -19`.
  3. **Off-Chain Envelope Encryption:** Per-revision AES-256-GCM DEK; блокчэйн дээр зөвхөн SHA-256 commitment.
  4. **Append-Only Hash-Chained Audit:** `REVOKE UPDATE/DELETE/TRUNCATE` + DB trigger + `pg_advisory_xact_lock`.
  5. **1-Byte PDF Tamper & Shadow-Attack Defense:** Client-side Web Worker SHA-256 + `%%EOF`/`ByteRange` шалгалт.
  6. **2026–2027 Regulatory Ready:** EU Battery Passport, RMI EMRT 2.11, EU CBAM, Монголын IFRS S2.

### Section 6: One Backend, Three Clients Architecture Band
- Clean 3-column hardware/software breakdown connecting to 1 hosted `API_BASE_URL`:
  - **Next.js Web (Vercel):** Public Verification, Buyer Export Gate, Lab HITL, Admin Audit.
  - **Tauri v2 Desktop (Linux/Windows):** Stronghold key vault, 60-second QR/NFC passwordless login, offline SQLite cache.
  - **Flutter Android APK (Redmi Note 12 Pro):** Field lot entry, passive NTAG 424 DNA NFC + QR scan, offline GPS outbox, hardware Keystore signing.

### Section 7: Final CTA & Grounded Footer
- Direct action bar: `Системд нэвтрэх (/login)` | `PDF шалгах (/verify)`.
- Footer columns: Product routes, Security & Standards references, Team `ERROR 404` (UB Blockchain Week 2026).

## 3. Performance & SEO Requirements
- Server-rendered static/hybrid page (`export const dynamic = 'force-static'` for marketing sections; client island strictly for the Lookup Bar and Privacy Toggle).
- LCP `< 1.5s`, zero layout shift (`CLS = 0`), zero external unverified CDN scripts, full OpenGraph metadata (`title`, `description`, `og:type`).
