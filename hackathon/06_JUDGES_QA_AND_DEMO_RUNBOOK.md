# 06 — Final Pitch Script (10 Min), Live Demo Runbook & 15 Judges Q&A

## 1. Stage 1 Attendee App Copy-Paste Kit (Deadline: 2026-11-30 23:59)
- **Team Name:** `ERROR 404`
- **Project Name:** `MineraProof`
- **Tracks:** `Түүхий эдийн худалдаа` (Commodity Trading) + `Өөрийн сэдэв` (Custom Topic)
- **Attachment:** `MineraProof_UBHack2026_OnePage_Proposal.pdf` (1 page A4, 90 KB)
- **Summary (MN):** MineraProof нь Монголын $7.62B зэс болон критикал минералын экспортын багц бүрийг уурхай (АМГТГ MV- + GPS), сэргээгдэх эрчим хүч (OLOLT I-REC), ISO 17025 лабораторийн гурвалсан Ed25519 гарын үсгээр баталгаажуулж, SHA-256 hash-ийг блокчейнд бэхэлдэг оффлайн-тэргүүн RWA паспорт юм. Говийн сүлжээгүй цэгт Flutter APK дээр `<200B Ed25519+CBOR` QR үүсгэж, гааль ба худалдан авагчид PDF-ийн 1 байтын засварыг шууд илрүүлэн RMI EMRT 2.11 ба EU Battery Passport (2027-02-18) шаардлагад нийцүүлнэ.

## 2. 10-Minute Final Pitch & Live Demo Choreography (2026-12-04 @ TenGer TV)
- **00:00–01:00 (Slides 1–2):** Hook with verified 2026 stats (`$7.62B / 42.7%` copper, `40+` docs, `7–35d` lab delays, `2.6%` ESG software, `82 days` to EU Battery Passport).
- **01:00–02:30 (Slide 3):** 3-party Ed25519 RWA chain (`LOT → SAMPLE → REPORT + REV`), off-chain AES-256-GCM encryption + event-driven on-chain SHA-256 anchor, `<200B` offline QR.
- **02:30–07:00 (Slide 4 + LIVE DEMO):**
  1. Mirror **Redmi Note 12 Pro** via USB `scrcpy` on Arch Linux workstation → enable **Airplane Mode**.
  2. Create lot on **Flutter APK** (GPS + `MV-` license) → sign with Android Keystore → display `<200B` QR.
  3. Disable Airplane Mode → watch SQLite sync queue flush to Backend.
  4. On **Next.js Web Portal**, attach OLOLT I-REC + run Gemini API Lab PDF Parser (Screen 17) → human auditor signs → anchor hash on BNB Testnet/Anvil.
  5. Modify **1 byte** in the assay PDF → drop into Public Verifier → instant red **TAMPERED** alert.
  6. Show Buyer/Customs **Export Decision Gate** (Screen 25) approving clean lot.
- **07:00–08:30 (Slides 5–6):** Competitor white space (LMEpassport blind spot) + transparent **Real vs. Simulated** table.
- **08:30–10:00 (Slides 7–8):** Concrete 90-day Mongolia pilot (OLOLT 99.3% free I-REC, 530 MW Gobi auction, SGS/ALS, MNMA/ТоС) + close.

## 3. Top 15 Judges Q&A Defense Playbook
1. **Why blockchain instead of Postgres?** A single company/ministry admin can silently edit Postgres. Four mutually distrusting parties (mine, foreign buyer, customs, green bank) verify off-chain AES-256-GCM encrypted files against neutral on-chain SHA-256 + `effective_revision` commitments.
2. **Copper isn't in EU CBAM yet—why now?** True—copper is not in CBAM Annex I yet, but copper & lithium ARE directly in **RMI EMRT 2.11 (Apr 2026)** and **LME Insight** green metal premiums; lithium/graphite hit **EU Battery Passport (Feb 18, 2027)**; Mongolia mandates **IFRS S2 in 2028**.
3. **Garbage-in / Physical cargo swap?** Solved via 4 layers: tamper-evident QR/NFC seal + multi-point mass balance weighbridge reconciliation + independent ISO 17025 lab Ed25519 cross-signing + offline GPS/timestamp.
4. **Why not LMEpassport / Minespider / Circulor?** LMEpassport only tracks refined metal and exempts LME Copper CoAs; Minespider is AWS/cloud-dependent; Circulor takes 18–24 months + private microwave/Oracle Cloud. MineraProof is the offline-first mine-to-smelter bridge.
5. **No 4G in Omnogovi?** Flutter APK signs locally via Android Keystore (`<200B` CBOR QR) and queues in SQLite; syncs & anchors on-chain when connectivity returns.
6. **Offline revocation (`Voided`)?** Offline QR cryptographically proves authenticity & integrity; revocation freshness requires online sync (explicitly badged in UI).
7. **Commercial confidentiality?** Zero plaintext on-chain; off-chain AES-256-GCM envelope encryption; only 32-byte SHA-256 hashes anchored.
8. **Why Gemini API instead of local AI?** Zero GPU workstations needed; `gemini-2.5-flash` structured JSON output parses scanned lab PDFs for pennies; human ISO 17025 auditor still signs every value.
9. **Does encryption / hashing need 2–3 workstations?** No—AES-256-GCM & Ed25519 take <2 ms per file, and anchoring is event-driven per lot, not per block.
10. **93.2% of exports go to China—why does this matter?** China Customs enforces automated document-cargo consistency checks in 2026, and Chinese smelters supplying EU/Korean EV OEMs increasingly demand upstream EMRT 2.11 provenance.
11. **Enough Mongolian I-RECs?** OLOLT has 148.1 GWh issued with 99.3% unretired for batch pilots, plus 530 MW Gobi auction (2028) and unregistered Tsetsii (50 MW) / Sainshand (55 MW) wind farms.
12. **Business model?** Free 90-day pilot → B2B SaaS ($6k–$18k/yr per exporter) + per-lot verification fee + green bank/auditor API access.
13. **Key compromise / staff turnover?** Org & DID Key Management (Screen 16) supports key rotation & revocation without invalidating historical signed lots.
14. **Works without government APIs on Day 1?** Yes—Day 1 B2B loop (Mine + SGS/ALS Lab + OLOLT I-REC → Buyer/Green Bank) works independently; MRPAMA & Customs are Phase 2 accelerators.
15. **Measurable Mongolia impact?** Cuts 7–35 day lab/paper bottlenecks to hours, protects ~19% verified-vs-default carbon cost spreads, and bridges Mongolia's 2.6% ESG software gap ahead of 2028 IFRS S2.
