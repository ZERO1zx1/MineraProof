# `tests/` & `fixtures/` — Cross-Language Crypto QA & Security Test Matrix (Pool 10 · v7.0)

## 1. Mandatory Cross-Language Golden Vectors (`fixtures/crypto/`)
CI MUST verify bit-for-bit identical output across **Rust (`trust-core`)**, **TypeScript (`frontend`)**, and **Dart (`mobile`)**:
- **JCS UTF-16 Sort Gate (`jcs_utf16_sort.json`):** `{"😀": 1, "\uE000": 2}` MUST serialize to `{"😀":1,"\uE000":2}` (catches broken code-point sorters like `serde_jcs`).
- **JCS Numbers & Mongolian Unicode:** RFC 8785 Appendix B floats, `-0 → 0`, reject `> 2^53 - 1` raw ints & `NaN`/`Infinity`/`undefined`, preserve Cyrillic NFC vs. NFD without silent mutation.
- **Deterministic CBOR (RFC 8949 §4.2.1):** Pin **`cbor2::KeyOrder::Bytewise`** (Rust), **`cborg` `rfc8949EncodeOptions`** (TS), **`c2pa_codec`** (Dart) — test integer keys `100` (`0x1864`) sorting before `-1` (`0x20`) to catch RFC 7049 length-first bugs.
- **Wycheproof Ed25519 Corpus:** Vendor [`C2SP/wycheproof` `ed25519_test.json`](https://github.com/C2SP/wycheproof/blob/master/testvectors_v1/ed25519_test.json) verifying rejection of `S >= L`, small-order/weak public keys (`verify_strict`), and `R` torsion malleability.

## 2. End-to-End Negative Security Test Matrix (`tests/security/`)
| Test ID | Attack Vector | Expected Assertion | Standard |
| :--- | :--- | :--- | :--- |
| `SEC-PDF-01` | 1-byte PDF tamper + `%%EOF` incremental-update shadow attack | SHA-256 mismatch → `422 TAMPERED`; byte-range check rejects appended tail | [arXiv:2507.00827](https://arxiv.org/pdf/2507.00827) |
| `SEC-QR-01` | Replay & expiry on 60s Desktop QR login challenge | Atomic single-use `jti` → `409 CHALLENGE_REUSED`; `t > 60s` → `401 CHALLENGE_EXPIRED` | [NIST SP 800-63B-4](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63B-4.pdf) |
| `SEC-OTP-01` | OTP brute-force & credential stuffing | Lockout after 3 attempts + rate-limit `429/423` with zero user-existence oracle | [NIST SP 800-63B-4 §3.2.2](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63B-4.pdf) |
| `SEC-RBAC-01` | `DRIVER` attempting to read commercial prices (`BOPLA`/`BFLA`) | Price fields stripped at serializer; commercial endpoints return `403 Forbidden` | [OWASP API3/API5:2023](https://api-security.owasp.org/editions/2023/en/0xa3-broken-object-property-level-authorization/) |
| `SEC-RBAC-02` | `PUBLIC` scan attempting to read driver PII (`BOLA`/`BOPLA`) | Driver `national_id`, `phone`, `license_plate`, `full_name` redacted/absent | [OWASP API1/API3:2023](https://api-security.owasp.org/editions/2023/en/0xa1-broken-object-level-authorization/) |
| `SEC-SYNC-01` | Offline fork (`mobile-A` & `mobile-B` both push `parent_hash = H0`) | Second push returns `409 SYNC_CONFLICT` with head `H1`; never overwrites | Optimistic concurrency |

## 3. Synthetic Mongolia Fixtures (`is_synthetic: true`) & 90-Day Pilot QA Gates
- All demo/test fixtures MUST carry `"is_synthetic": true` (`irec_ololt_synthetic.json` with `0.7863 tCO2/MWh`, `sgs_imme_synthetic.pdf` `MNAS TL09`, `als_ub_synthetic.pdf` `CRUSH-01/MILL-01`, `mnma_toc_esg_synthetic.json`).
- **Days 1–30:** 100% CI pass on cross-language crypto vectors + 0 silent data loss on `SYNC_CONFLICT`.
- **Days 31–60:** 100% pass on `SEC-PDF-01`, `SEC-QR-01`, `SEC-OTP-01`, `SEC-RBAC-01/02`.
- **Days 61–90:** End-to-end live pilot (`is_synthetic: false`): Mine → SGS/ALS PDF hash → OLOLT I-REC → MNMA TSM / ТоС ESG export.
