# `fixtures/lot-cu01-happy/` — Happy-Path Verified Copper Lot Fixture (`is_synthetic: true` · v9.0)

## 1. Canonical Lot Payload (`lot_cu01_rev1.json`)
- `"is_synthetic": true`, `"lot_code": "MN-CU-2026-0001-SYN"`, `"mv_license": "MV-000000-SYN"`
- `"net_weight_t": "1000.0000"`, `"cu_grade_pct": "22.3500"`, `"moisture_pct": "8.4000"` (all RFC 8785 string-encoded decimals)
- `"seal_uid_ntag424": "04A1B2C3D4E5F6"`, `"seal_ctr": 1`
- `"latest_revision": 1`, `"effective_revision": 1`, `"status": "ANCHORED_EFFECTIVE"`

## 2. Attached Synthetic Evidence
- **Renewable Energy (`irec_ololt_synthetic.json`):** `issuer: "OLOLT Center (SYNTHETIC)"`, `registry: "Evident-Sandbox"`, `facility: "Govi Solar 25.2 MW (SYNTHETIC)"`, `mwh_redeemed: "420.00"`, `residual_mix_tco2_mwh: "0.7863"`.
- **Assay Certificate (`sgs_imme_synthetic.pdf`):** `lab_name: "SGS-IMME Mongolia LLC (SYNTHETIC)"`, `accreditation: "MNAS TL09 (MNS ISO/IEC 17025)"`, `report_no: "UC000000-SYN"`, known golden `SHA-256` digest.
- **ESG Metadata (`mnma_toc_esg_synthetic.json`):** `frameworks: ["MNMA-TSM", "MSFA-ToC-Mining"]`, `emrt_version: "2.11"`.

## 3. Automated Test Assertions
1. Cross-language JCS + SHA-256 + Ed25519 (`verify_strict` / `zip215: false`) passes identically in Rust, TypeScript, and Dart.
2. WebCrypto Worker hashes `sgs_imme_synthetic.pdf` → returns `VERIFIED` in `<50 ms`.
3. `GET /api/v1/public/passport/MN-CU-2026-0001-SYN` omits `driver_user_id`, `vehicle_plate`, `commercial_price_enc` (`SEC-RBAC-02`).
4. `DRIVER` role `GET /api/v1/lots/:id` omits `commercial_price_enc` (`SEC-RBAC-01`).
