# `fixtures/lot-cu01-voided-tampered/` — 1-Byte Tamper, Shadow Attack & `VOIDED` Fixture (`is_synthetic: true` · v9.0)

## 1. Scenario A — 1-Byte PDF Tamper (`SEC-PDF-01a`)
- Input: `sgs_imme_tampered_1byte.pdf` — exact copy of `sgs_imme_synthetic.pdf` with **1 single byte changed** (`22.35` → `23.35`).
- **Expected Assertions:**
  - Browser WebCrypto Worker computes a completely different 64-char SHA-256 (avalanche effect).
  - UI renders high-contrast crimson **`TAMPERED — HASH MISMATCH DETECTED`** banner with side-by-side expected vs. computed hashes.
  - Export Decision Gate hard-locks the `[✓] APPROVE` button; `audit-service` logs `TAMPER_DETECTED` and triggers Resend + SendSMS.mn escalation.

## 2. Scenario B — PDF Incremental-Update Shadow Attack (`SEC-PDF-01b`)
- Input: `sgs_imme_shadow_eof.pdf` — valid PDF with an appended incremental update after the original `%%EOF` redefining visible text objects.
- **Expected Assertion:** `doc-parser` byte-range / multi-`%%EOF` inspection returns **`422 PDF_SHADOW_ATTACK_DETECTED`**.

## 3. Scenario C — Superseded / `VOIDED` Historical PDF
- Input: Unmodified byte-exact copy of superseded `Rev.0` PDF (`sgs_rev0_synthetic.pdf`).
- **Expected Assertion:** Computed SHA-256 matches historical `Rev.0`, NOT active `effective_revision = 1` → UI MUST display amber/slate **`VOIDED — SUPERSEDED OR REVOKED`** banner (NEVER green `VERIFIED`).
