# 03 · SECURITY & COMPLIANCE RULES

* **Android Keystore (`mobile/`):** Flutter дээр `flutter_secure_storage` (Android Keystore) ашиглаж `Ed25519` хувийн түлхүүрийг хамгаална.
* **Desktop Stronghold (`desktop/`):** Tauri v2-ийн `tauri-plugin-stronghold` ашиглана (`keyring` Android дээр ажиллахгүй тул ашиглахгүй).
* **Append-Only:** `audit_logs` ба `report_revisions` дээр `UPDATE`/`DELETE` PostgreSQL trigger-ээр хаалттай.
* **RBAC + Supabase RLS:** 6 дүр (MINE_OPERATOR, DRIVER, ENERGY_PROVIDER, LAB_AUDITOR, CUSTOMS_BUYER, SECURITY_ADMIN) зөвхөн өөрийн эрхтэй өгөгдөлд хандана.
* **Offline QR/NFC хязгаарлалт:** Offline скан нь криптограф жинхэнэ эсэхийг (`Ed25519`) 100% шалгана; харин дараа нь `Voided` болсон эсэхийг онлайн синхрончлолоор баталгаажуулна.

## Desktop QR/NFC Login Challenge Rules (v6.0)
- Every Desktop QR/NFC login challenge uses a 32-byte CSPRNG nonce with a strict **60-second TTL** and **single-use consumption** to prevent replay or session hijacking.
- Registered **Gmail / Phone Number + Password** login enforces Argon2id hashing, brute-force rate limiting, and audit-logged device binding.

## OTP & Transactional Messaging Rules (v6.0)
- Email OTP via **Resend** (SMTP/API) and Mongolian SMS OTP via **SendSMS.mn** enforce 6-digit CSPRNG codes, **5-minute TTL**, single-use invalidation, and max 3 attempts + rate limiting.
- API keys (`RESEND_API_KEY`, `SENDSMS_MN_API_KEY`, `SENDSMS_MN_TOKEN`) live strictly in server-side environment secrets—never bundled into Flutter APK, Tauri Desktop, or Next.js client bundles.
