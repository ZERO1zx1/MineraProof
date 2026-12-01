# `infra/` — Local/Hosted Stack, Server-Side `.env`, Resend & SendSMS.mn

## 1. Unified Single-Backend Hosting & Zero-Secret Client Hygiene
- **1 Backend + DB:** Cloud (**Vercel** Next.js Route Handlers + `proxy.ts` + **Supabase**) or the bundled local Docker Compose stack. Local production mode uses PostgreSQL and the same Rust API; it is not the in-memory demo store.
- Start locally from the repository root with `./mineraproof up`; use `./mineraproof status`, `./mineraproof logs`, and `./mineraproof down` for operations.
- The persistent stack waits for the API's database-backed `/readyz` before starting the web app. The DB-free synthetic demo checks `/healthz` instead. See the [operations runbook (MN)](../docs/PRODUCTION_READINESS_MN.md) for verification and incident triage.
- **Supabase 2026–2027 Key Migration:** Use `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` (`sb_publishable_...`) in clients and `SUPABASE_SECRET_KEY` (`sb_secret_...`) strictly on server (legacy `anon`/`service_role` keys deprecated early 2027) ([Supabase API Keys](https://supabase.com/docs/guides/getting-started/api-keys)).
- **Zero Secrets in APK/Desktop:** NEVER pass API secrets via `--dart-define`, `flutter_dotenv`, `envied`, or `VITE_*` — all are extractable via `apktool`/`strings`/Frida ([OWASP MASWE-0004](https://mas.owasp.org/MASWE/MASVS-STORAGE/MASWE-0004/)). Clients store ONLY `API_BASE_URL` + `sb_publishable_...` + runtime user JWT in Keystore/Stronghold.
- **CORS:** Explicit origin allowlist for Next.js Web (never `*` with credentials); Tauri uses `@tauri-apps/plugin-http` (Rust-side, bypasses WebView CORS); Flutter native HTTP bypasses CORS so enforce JWT + RLS + rate limits server-side.

## 2. Resend (`smtp.resend.com:465` + REST API)
- **Supabase Custom SMTP:** Host `smtp.resend.com`, Port `465`, User `resend`, Password `RESEND_API_KEY` (required since Supabase's default SMTP is capped at 2 emails/hr and blocks Free-tier template customization as of Jun 3, 2026) ([Resend Supabase SMTP](https://resend.com/docs/send-with-supabase-smtp); [Supabase Changelog](https://supabase.com/changelog/46599-changes-to-email-template-customisation-on-free-tier)).
- **Free Tier & Deliverability:** 3,000 emails/mo, **100 emails/day** (resets 00:00 UTC); verify dedicated subdomain (`auth.mineraproof.mn`) with SPF, DKIM, and DMARC (`p=none → quarantine → reject`).
- **OTP Template Rule:** Send 6-digit `{{ .Token }}` (prevents enterprise email scanners prefetching `{{ .ConfirmationURL }}`) and **disable link/open tracking** in Resend for auth emails.

## 3. SendSMS.mn (`sendsms.mn`) Mongolian `+976` SMS OTP
- **API & Pricing:** `POST https://api.sendsms.mn/api/user/send` (`apiKey`, `apiToken`, `phone`, `message`, `type: "standard"|"premium"`, up to 100 numbers/req; PAYG `0₮/mo` + `55₮/SMS` standard / `80₮/SMS` premium) ([SendSMS.mn](https://sendsms.mn/)). Integrate via Supabase **Send SMS Hook** (verify `SEND_SMS_HOOK_SECRET`, validate `^\+976[689]\d{7}$`, strip `+976` to 8 digits).
- **70-Char Cyrillic Billing Rule:** A single Cyrillic char switches SMS from GSM-7 (160 chars) to **UCS-2 (70 chars)**. Keep Cyrillic OTP strictly **≤ 70 chars** (e.g., `MineraProof: Таны код 482910. 5 минут хүчинтэй.` = 48 chars) or Latin GSM-7 ≤ 160 chars to avoid 2× SMS cost.
- **Anti-Pumping & OTP Security:** CSPRNG 6-digit OTP (stored salted hash), **5-min TTL**, single-use, **max-3-attempt lockout**, geo-allowlist `+976[689]` only, 1 req/IP/min + 60s resend cooldown + Turnstile CAPTCHA ([OWASP MFA Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Multifactor_Authentication_Cheat_Sheet.html)).
