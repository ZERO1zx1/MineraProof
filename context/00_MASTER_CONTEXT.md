# 00 · Master Context — MineraProof (v6.0 · Audited 2026-11-29)

- **Team:** `ERROR 404` (2–3 engineers · Arch Linux GNOME workstation · Redmi Note 12 Pro Android 14 / API 34 / `arm64-v8a` demo device)
- **Project:** **MineraProof** — Offline-First Critical Minerals & Carbon Passport (RWA) for Mongolia
- **Event:** [UB Blockchain Week 2026 Hackathon](https://www.ubblockchainweek.net/hackathon/) · Prize Pool: ₮5,000,000 (1st: ₮3M, 2nd: ₮2M)
- **Tracks:** `Түүхий эдийн худалдаа` (Commodity Trading) + `Өөрийн сэдэв` (Custom Topic)
- **Бүртгэл:** 2026-12-01 23:59 (УБ), [Attendee app](https://www.ubblockchainweek.net/app/hack/). Удирдамжид 8 багийг 12/02-нд сонгоно. Финалын огноо албан ёсны эх сурвалжуудад зөрүүтэй. [Эх сурвалжийн тулгалт ба бэлтгэл](04_HACKATHON_CONTEXT.md).

> Бодит код ба үлдсэн ажлын төлөв: [2026-12-01 хэрэгжилт](07_VERIFIED_IMPLEMENTATION_2026-12-01.md). Доорх архитектур нь зорилтот загвар. Тайзан дээр зөвхөн шалгасан хэрэгжилтийг бэлэн гэж танилцуулна.

## Unified Architecture Lock (v6.0)
1. **Single Hosted Backend (`backend/` — 9 Decoupled Modules):**
   `trust-core`, `api-gateway`, `sync-service`, `audit-service`, `messenger-service`, `doc-parser`, `chain-anchor`, `database`, and **`ai-assistant`** (Google Gemini API + RAG, zero local GPU workstations, strict Human-in-the-Loop signing boundary).
   - **Hosting & `.env` Rule:** Only **1 Backend + DB** is hosted (Vercel + Supabase for cloud, or Arch Linux local server for USB demo). All API secrets (`RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `SENDSMS_MN_TOKEN`, `GEMINI_API_KEY`, DB/Chain keys) live **strictly in server-side `.env`** — never bundled into Flutter APK, Tauri Desktop, or browser JS.
2. **3 Clients Connecting to One `API_BASE_URL`:**
   - **Web (`frontend/` — Next.js):** Role portals, Public Passport, 1-Byte PDF Tamper Verifier, Export Decision Gate (`CORS` enabled).
   - **Desktop (`desktop/` — Tauri v2 + Stronghold + SQLite):** Weighbridge CSV & office ops; supports **passwordless QR/NFC login via Mobile App** (60s single-use Ed25519 challenge) + registered Gmail/Phone + Password.
   - **Mobile (`mobile/` — Flutter/Dart Android APK for Redmi Note 12 Pro):** Keystore-protected software Ed25519 signing, SQLite offline sync queue, `<200B Ed25519+CBOR` QR, **online live GPS tracking** (local SQLite buffer when 4G drops), USB `scrcpy` + `adb reverse tcp:8080 tcp:8080` stage demo.
3. **Physical Passive Tag & 6-Role RBAC:**
   - Compact **battery-free passive QR/NFC passport tag** on cargo seals (GPS lives in Flutter Mobile App, not the tag).
   - **6 Authenticated Roles** (`MINE_OPERATOR`, `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN`) + `PUBLIC` unauthenticated scan (hiding driver PII & commercial prices).
4. **Auth & OTP Channels:**
   - Desktop passwordless QR/NFC Mobile App approval + Registered **Gmail / Phone Number + Password**.
   - **Resend** (`smtp.resend.com:465` + HTTP API, 3,000 emails/mo free) for Gmail OTP & notifications; **SendSMS.mn** (`sendsms.mn`) for Mongolian 8-digit (`+976`) SMS OTP & urgent alerts (6-digit code, 5-min TTL, single-use).

## Verified Nov 2026 Market & Regulatory Anchors
- Mongolia copper concentrate exports: **USD 7.62B (42.7% of total exports)** in Jan–Oct 2026 (#1 export).
- Border bottleneck: **40+ paper documents**, **7–35 day** Central Customs Lab delays; only **2.6%** of Mongolian organizations use ESG software (IFRS S2 mandatory 2028).
- Ready 90-day pilot infrastructure: **OLOLT I-REC** (148.1 GWh issued, **99.3% available**, residual mix 0.7863 tCO2/MWh), **530 MW Gobi Renewable Auction** (7.9¢/kWh, Sep 24, 2026), **SGS-IMME (MNAS TL09)** & **ALS UB (Webtrieve™)**.
- Regulatory cliff: **EU Battery Passport** mandatory **Feb 18, 2027**; **RMI EMRT 2.11** (Apr 17, 2026 — includes Copper & Lithium); **EU CBAM** Q3 2026 **€82.32/tCO2e** (+10%/+20%/+30% default mark-up, ~19% verified savings).
