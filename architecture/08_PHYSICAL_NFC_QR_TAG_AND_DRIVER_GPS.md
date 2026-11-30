# 08 — Passive QR/NFC Passport Tag, Driver Role RBAC, Mobile GPS & Desktop QR/NFC Login

## 1. Compact Battery-Free Physical Passport Tag (QR + NFC)
- **Hardware Choice:** Small, passive, battery-free **QR + NFC physical tag** (e.g., ruggedized NTAG 424 DNA / NTAG 216 inlay + laser-etched `<200B Ed25519+CBOR` QR code) attached directly to the mineral concentrate bulk bag seal or haul container.
- **Why GPS Is NOT Inside the Tag (Engineering Trade-Off):**
  - Embedding an active GPS module inside every physical mineral tag requires a **battery**, which drives up per-lot hardware cost, fails in extreme South Gobi winter temperatures (-30°C to -40°C), and creates disposable battery waste.
  - **MineraProof Solution:** Keep the physical tag **100% passive (zero battery, pennies per tag)** and move **GPS telemetry into the Flutter Mobile App** carried by drivers and checkpoint operators.

## 2. Role-Based Access Control (RBAC) Across Mobile, Desktop & Web
Every user role has scoped login access across **Flutter Mobile App**, **Tauri v2 Desktop**, and **Next.js Web Portal**, and scanning the physical QR/NFC tag reveals data strictly scoped to the scanner's authenticated role:

| Role | Platforms | Scoped Data & Permissions on QR/NFC Scan |
| :--- | :--- | :--- |
| **Public (Unauthenticated)** | Web / Any Phone | Public passport summary only (`LOT-ID`, `MV-` license, Verified/Voided status, `effective_revision`, I-REC badge). **Zero driver PII or commercial prices.** |
| **`DRIVER` (Жолооч)** | **Mobile App**, Web, Desktop | Own profile & assigned haul info only: driver identity, vehicle/plate number, assigned `LOT-ID`, seal scan handoff, departure/checkpoint/arrival GPS logging. |
| **`MINE_OPERATOR`** | Mobile App, Desktop, Web | Lot creation, weighbridge CSV import, `MV-` license binding, seal assignment, dispatch sign-off. |
| **`ENERGY_PROVIDER`** | Web, Desktop | I-REC / PPA Scope 2 certificate attachment & Ed25519 signing. |
| **`LAB_AUDITOR`** | Web, Desktop | ISO/IEC 17025 assay PDF upload, Gemini API extraction review (Screen 17), Ed25519 certification & revision issuance. |
| **`CUSTOMS_BUYER`** | Web, Mobile App | Full compliance dossier (`EPCIS 2.0` / `EMRT 2.11`), 1-Byte PDF Tamper Verifier, Export Decision Gate (Screen 25). |
| **`SECURITY_ADMIN`** | Web, Desktop | Org & DID Key Management (Screen 16), key rotation/revocation, audit logs & sync conflict resolution. |

## 3. Mobile GPS Telemetry (Online-Only Live Sync + Local Buffer)
- **Online Live Tracking:** The Flutter Mobile App streams live GPS coordinates and QR/NFC seal scan checkpoints whenever cellular (4G/LTE) or Wi-Fi connectivity is available.
- **Offline Local Checkpoint Buffer:** When cellular signal drops in remote South Gobi zones, the phone saves signed checkpoint coordinates + timestamps locally into encrypted **SQLite** and syncs automatically once back online.

## 4. Dual-Mode Authentication: Desktop QR/NFC Mobile Approval + Gmail/Phone Password
- **Method A — Passwordless Desktop Login via Mobile App (QR / NFC):**
  1. **Tauri v2 Desktop** (e.g., on a shared mine office or weighbridge PC) requests a single-use 32-byte challenge nonce (`TTL = 60s`) from `api-gateway` and displays it as a **QR code** (or via local NFC reader).
  2. User opens the authenticated **Flutter Mobile App**, scans the Desktop QR (or taps NFC), and confirms via **Android Keystore biometric unlock**.
  3. The Mobile App signs `challenge_nonce | desktop_device_id | timestamp` with the user's hardware-backed **Ed25519** key and submits approval to the backend.
  4. Backend verifies signature + single-use nonce (anti-replay) and mints a role-scoped Desktop session — **no password is ever typed on shared field/office PCs**.
- **Method B — Registered Account Credentials (Fallback / Standard):**
  - Users can also authenticate across **Web, Desktop, and Mobile** using their registered **Gmail (email) OR Phone Number + Password** (Argon2id password hashing, rate-limited login, and full session audit logging in `audit-service`).

## 5. Transactional Email (Resend SMTP/API) & Mongolian SMS OTP (SendSMS.mn) (v6.0)
- **Email OTP & Notifications — Resend (`resend.com`):**
  - Free tier covers **3,000 emails/month (100/day)** with both REST API (`POST /emails`) and **SMTP Relay** (`smtp.resend.com`, port `465`, user `resend`, API key as password — integrates directly into Supabase Auth Custom SMTP) ([Resend Pricing](https://resend.com/pricing); [Resend Send Email Docs](https://resend.com/docs/api-reference/emails/send-email)).
  - Handles: Gmail OTP login/verification codes, password resets, new Desktop device login alerts, and lab revision / escalation notices.
- **Mongolian SMS OTP & Field Alerts — SendSMS.mn (`sendsms.mn`):**
  - Local Mongolian enterprise SMS API supporting 8-digit Mongolian phone numbers (`+976`) for **OTP login/verification codes** and critical field alerts via API key + token ([SendSMS.mn](https://sendsms.mn/)).
  - Handles: Driver & operator phone-number OTP verification, 2FA login codes, and urgent tamper/Export Gate block alerts.
- **OTP Security Rules:** 6-digit CSPRNG OTP, **5-minute TTL**, single-use consumption, max 3 verification attempts per code, and per-IP/per-number rate limiting.
