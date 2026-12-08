# MineraProof — Senior-Level Website & Web Portal System Design Context (Next.js / React · Zero-Code Spec)

**Хамрах хүрээ:** **MineraProof Website & Organization Web Portal** (`frontend/`). Байгууллагын **Private Local Backend** (`API_BASE_URL`, анхдагч `http://127.0.0.1:8080`) дээр холбогдож ажиллах **Бүтээгдэхүүний Нүүр хуудас (Landing)**, **Нээлттэй 1-Байт PDF Шалгагч (`/verify`)**, болон **60 секундийн Mobile QR нэвтрэлттэй Байгууллагын Портал** (`/portal/*`).

---

## 1. Архитектурын Зарчим ба Хилийн Зааг

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│  MINERAPROOF WEBSITE & WEB PORTAL (frontend/ · Browser Client)               │
│  ┌──────────────────────────┐  ┌──────────────────────────────────────────┐  │
│  │ Public Layer (No Login)  │  │ Authenticated Org Portal (60s QR Login)  │  │
│  │ • Editorial Landing Page │  │ • Overview & Lot Inspector               │  │
│  │ • 3D Card Visual Preview │  │ • Lab Rev.1 → Rev.2 Approval             │  │
│  │ • Live 1-Byte PDF Check  │  │ • Buyer Export Gate (APPROVE/HOLD/BLOCK) │  │
│  │ • MN / EN Live Switcher  │  │ • Security Admin 7-Col Audit & Sessions  │  │
│  └────────────┬─────────────┘  └────────────────────┬─────────────────────┘  │
└───────────────┼─────────────────────────────────────┼────────────────────────┘
                │ HTTPS / Private LAN REST + WS       │ (No Passport App on Web!)
                ▼                                     ▼
        [ Private Local Backend (Rust Axum + PostgreSQL 17 · 127.0.0.1:8080) ]
```

### 5 Хатуу Веб Инженерчлэлийн Дүрэм
1. **No Passport App on Web:** Ажилтны Паспорт (хувийн түлхүүр, NTAG 424 DNA, HCE) **хэзээ ч веб хөтөч дээр амьдрахгүй** — зөвхөн Android Mobile болон биет чип дээр байна. Веб нь зөвхөн Mobile Паспортоор 60 сек QR баталгаажуулж нэвтэрдэг клиент.
2. **Zero Client-Side Secrets:** `NEXT_PUBLIC_*` эсвэл Vite `VITE_*` хувьсагч дотор зөвхөн `API_BASE_URL` байна; `DATABASE_URL`, `KMS_KEK_SECRET`, `NFC_SDM_KEY` болон API түлхүүрүүд хэзээ ч frontend bundle руу орохгүй.
3. **100% Local Client-Side PDF Hashing:** `/verify` хуудас дээр хэрэглэгчийн оруулсан PDF файл сервер рүү upload хийгдэхгүй — хөтөч дотор `crypto.subtle.digest('SHA-256')` (+ non-HTTPS үед pure-JS FIPS 180-4 SHA-256 fallback)-аар шууд тооцож зөвхөн 64 тэмдэгт хэшийг `POST /api/v1/verify/pdf-hash` руу илгээнэ.
4. **Localhost-Safe Auth & CSP:** `APP_ENV=local` дээр `http://127.0.0.1:8080` болон `ws://127.0.0.1:8080` дээр `Secure` cookie гацаа болон `upgrade-insecure-requests` / HSTS блок үүсгэхгүй.
5. **Fact-Checked Public Copy Only:** Нүүр хуудсан дээр зөвхөн баталгаажсан тоо баримт орно (`$7.62B` 2026 оны 1–10 сар MICC, `40+` баримт Sxcoal, `46%` буюу 38/82 IEA 2026) — ямар ч баталгаагүй CBAM эсвэл зохиомол тоо оруулахгүй.

---

## 2. Визуал Систем ба UI/UX Дизайн Стандарт

- **Өнгөний систем:** Бараан обсидиан (`#070A10` / `#0B0F17`), glass карт (`#111827` + `1px solid rgba(255,255,255,0.08)`), зэс акцент (`#F59E0B` / `#D97706`), ногоон `VERIFIED` (`#10B981`), улаан `TAMPERED/VOIDED` (`#EF4444`).
- **Типографи:** `Inter` (UI) + `JetBrains Mono` (`tabular-nums` — хэш, жин, тоолуур, хувилбар).
- **Хос хэл (`MN / EN`):** Дээд цэсэнд шууд солигдох Монгол (анхдагч) болон Англи хэлний толь.
- **Responsive & Zero-Clutter:** Гар утас, таблет, десктоп бүх дэлгэцэнд хэвтээ гүйлгээгүй (`overflow-x: hidden`), нэг мөрөнд багтах цэс, далд `Техникийн дэлгэрэнгүй ▸` хэсэгтэй.

---

## 3. Вебсайтын Үндсэн Хуудсууд ба Интерактив Функцүүд

### 3.1. Бүтээгдэхүүний Нүүр Хуудас (`/`)
1. **Sticky Glass Navbar:** `MineraProof` лого, хэсгийн холбоосууд (`1-Байт Шалгагч`, `Интерактив Демо`, `3 Клиент Систем`, `Аюулгүй Байдал`), `MN / EN` товч, **`PDF Шалгах`** болон **`Портал Нэвтрэх`** CTA.
2. **Hero Хэсэг:**
   - Гол мессеж: Компанийн өөрийн Private LAN серверт ажиллах 1-байтын нарийвчлалтай баталгаажуулалт ба биет NFC Паспорт.
   - Баруун талд: Хулганаар хазайж, дарахад ар тал руугаа эргэдэг **3D Employee Contract Passport** интерактив карт (урд талд `NTAG 424 DNA` + гэрээний дугаар, ар талд `COSE_Sign1 <200B` + `HCE AID`).
   - Баталгаажсан 3 тоо баримтын карт: **$7.62B** ([MICC](https://en.micc.mn/post/182184)), **40+** баримт ([Sxcoal](https://en.sxcoal.com/news/detail/1958404586075586561)), **46%** нууцлалын саад ([IEA 2026](https://iea.blob.core.windows.net/assets/35c00cf8-4f35-4394-9988-4eba52377c7e/Criticalmineraltraceabilityforenergyandeconomicsecurity.pdf)).
3. **Шууд 1-Байт PDF Шалгагч (`/verify` ба нүүр дээрх live хэсэг):**
   - Бодит файл чирж тавих + жишээ багцууд (`Rev.1 Active`, `Superseded`, `Voided`) + **`1 Байт Өөрчлөх (Tamper)`** туршилтын товч.
   - 64 тэмдэгт SHA-256 хэшийг тэмдэгт бүрээр улаанаар ялгаж харуулах + `TAMPERED`/`VOIDED` үед Export Gate товч хаагдах.
4. **Интерактив Протокол Туршилт (3 Таб):**
   - `60с Нэвтрэлт`: QR + 3 оронтой Anti-Quishing код + Mobile биометр баталгаажуулалт.
   - `Offline SQLite & 409`: Оффлайн Outbox бичилт + LAN залгах синк + `409 SYNC_CONFLICT` 2 баганат Diff.
   - `SHA-256 Аудит Гинж`: `prev_hash → curr_hash` бүрэн гинж шалгагч.
5. **3 Клиент Экосистем & Аюулгүй Байдлын 6 Баталгаа:** Mobile, Desktop (Tauri v2), Private Local Backend-ийн үүргийн ялгаа болон криптограф хамгаалалтууд ([NXP AN12196](https://www.nxp.com/docs/en/application-note/AN12196.pdf)).

### 3.2. Байгууллагын Портал (`/login` & `/portal/*`)
- **`/login` (60 сек QR Нэвтрэлт):** `WS /api/v1/auth/remote-ws` холбогдож QR + 3 оронтой код (`482`) + 60s тоолуур харуулна; Mobile 3D Паспорт дээр батламагц `POST /api/v1/auth/remote-login`-оор нэвтэрнэ.
- **`/portal/overview`:** Идэвхтэй багцууд (`GET /api/v1/lots`), хувилбарын түүх, баруун талын Detail Inspector.
- **`/portal/lab` (`LAB_AUDITOR`):** `Rev.0 → Rev.1 → Rev.2` батлах, PDF хэш бүртгэх (`POST /api/v1/lots/:code/revisions/portal` — вэб хөтөч device түлхүүр хадгалахгүй тул server-attested зам; native клиент `POST /api/v1/lots/:code/revisions` ашиглана).
- **`/portal/export-gate` (`CUSTOMS_BUYER`):** `APPROVE / HOLD / BLOCK` шийдвэр (`POST /api/v1/lots/:code/export-decision` — `VOIDED` багц дээр `APPROVE` хаалттай).
- **`/portal/audit` (`SECURITY_ADMIN`):** 7 баганат append-only аудит лог + `GET /api/v1/audit/verify` товч.
- **`/portal/profile`:** Ажилтны гэрээний мэдээлэл + Active Sessions (`GET/DELETE /api/v1/sessions`) зайнаас гаргах.

---

## 4. SDK, Framework & Packaging Stack (`frontend/`)

| Давхарга | SDK / Сан / Хэрэгсэл | Хувилбар ба Зориулалт |
| :--- | :--- | :--- |
| **Core Framework** | Next.js `15` (App Router) эсвэл Vite `6` + React `19` + TypeScript `5.x` | SSR/Static export (`output: 'export'`-оор Desktop Tauri-тай UI хуваалцах боломжтой) |
| **Styling & Icons** | Tailwind CSS `3.4+` / `4.x`, `lucide-react`, `clsx`, `tailwind-merge` | Obsidian/Copper дизайн систем, responsive layout |
| **Client-Side Crypto** | Browser `WebCrypto API` (`crypto.subtle`) + pure-JS FIPS 180-4 SHA-256 fallback | HTTP/LAN орчинд ч 1-байт PDF SHA-256 алдаагүй ажиллах |
| **Data Fetching & WS** | Native `fetch` wrapper (EdDSA Bearer / Refresh retry), `WebSocket` (60s auth + SSE fallback) | Private Local Backend (`API_BASE_URL`) холболт |
| **QR Rendering** | `qrcode` / цэвэр SVG QR generator | 60 сек Ephemeral Login Challenge QR зурах |
| **Validation & i18n** | `zod` (API DTO validation),轻量 JSON dictionary (`mn.json` / `en.json`) | Backend DTO зөрүү илрүүлэх, MN/EN хэл солих |
| **Build & Deploy** | Node `22 LTS`, Docker (`node:22-alpine` → `nginx:alpine` эсвэл static dist) | Дотоод LAN серверт Nginx/Caddy ард шууд асах |

---

## 5. Бүрэн Хавтас ба Файлын Бүтэц (`frontend/` · ~2,800–3,600 мөр)

```text
frontend/
├── package.json                                # next/vite, react, typescript, tailwindcss, lucide-react, zod
├── next.config.ts (эсвэл vite.config.ts)       # output: 'export' сонголт, local-safe headers (no HSTS on 127.0.0.1)
├── tailwind.config.ts                          # Obsidian (#070A10/#0B0F17), Surface (#111827), Copper (#F59E0B)
├── .env.example                                # NEXT_PUBLIC_API_BASE_URL=http://127.0.0.1:8080 (0 secrets)
│
└── src/
    ├── app/                                    # Routes
    │   ├── layout.tsx                          # Dark theme, Inter + JetBrains Mono, MN/EN provider, Toast
    │   ├── page.tsx                            # Editorial Landing + 3D Card + Live Verify + Sandbox
    │   ├── verify/page.tsx                     # Standalone Public 1-Byte PDF Verifier
    │   ├── login/page.tsx                      # 60s Mobile QR + 3-digit Anti-Quishing Login
    │   └── portal/
    │       ├── layout.tsx                      # Authenticated Sidebar Shell (Overview, Lab, Export, Audit, Profile)
    │       ├── overview/page.tsx               # KPI + Lots Table + Detail Inspector
    │       ├── lab/page.tsx                    # LAB_AUDITOR Revision & PDF Registration
    │       ├── export-gate/page.tsx            # CUSTOMS_BUYER Export Decision (VOIDED guard)
    │       ├── audit/page.tsx                  # SECURITY_ADMIN 7-Col Audit Chain Verifier
    │       └── profile/page.tsx                # Employee Contract + Active Sessions Remote Revoke
    │
    ├── components/
    │   ├── marketing/
    │   │   ├── Navbar.tsx                      # Sticky glass nav + MN/EN switcher + mobile drawer
    │   │   ├── PassportCard3D.tsx              # Interactive tilt/flip 3D Employee Contract Passport
    │   │   ├── ProtocolSandbox.tsx             # 3-tab demo (60s Auth, Offline 409 Diff, Audit Chain)
    │   │   └── EcosystemAndSecurity.tsx        # 3-client cards + 6 cryptographic guarantees
    │   ├── verify/
    │   │   ├── PdfDropzoneVerifier.tsx         # Local SHA-256 + 1-byte tamper test + 64-char hex diff
    │   │   └── VerdictBanner.tsx               # VERIFIED / SUPERSEDED / TAMPERED / VOIDED states
    │   └── portal/
    │       ├── RemoteQrCard.tsx                # WS challenge QR + 3-digit code + 60s countdown
    │       ├── ActiveSessionsTable.tsx         # GET/DELETE /api/v1/sessions
    │       └── AuditChainTable.tsx             # prev_hash → curr_hash verification table
    │
    ├── lib/
    │   ├── api.ts                              # Typed REST client (Backend endpoints + Refresh rotation)
    │   ├── sha256.ts                           # WebCrypto SHA-256 + Pure-JS FIPS 180-4 fallback
    │   ├── pdf_guard.ts                        # Client-side %PDF- / %%EOF quick structure check
    │   └── i18n/
    │       ├── mn.ts                           # Монгол хэлний бүрэн орчуулга
    │       └── en.ts                           # Англи хэлний бүрэн орчуулга
    │
    └── tests/
        ├── sha256_fallback.test.ts             # WebCrypto vs Pure-JS SHA-256 golden vector match
        └── verifier_states.test.ts             # VERIFIED / TAMPERED / VOIDED Export Gate lock test
```

---

## 6. Pre-Release Шалгах Хуудас
1. **Zero Console Errors & Non-HTTPS Fallback:** `http://127.0.0.1` дээр `crypto.subtle` байхгүй үед pure-JS SHA-256 автоматаар ажиллаж 1-байт PDF шалгагч алдаагүй гүйх.
2. **Zero-Secret Bundle Check:** `dist/` буюу `.next/` дотор ямар ч серверийн нууц түлхүүр ороогүйг шалгах.
3. **60s Login & Session Revoke:** Mobile 3D Паспортоор веб рүү нэвтрээд, Mobile Profile-аас `Sign Out` дарахад веб сесс шууд хаагдах.
4. **Responsive & i18n QA:** 375px гар утас болон 1440px дэлгэц дээр хэвтээ scroll гарахгүй, `MN / EN` солиход бүх текст цэвэрхэн шинэчлэгдэх.
