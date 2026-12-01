# MineraProof — Mineral & Carbon Passport Core Specification (v6.0)

This is the single source of truth for the **MineraProof Passport**—both its **Physical Passive QR/NFC Tag** and its **Digital Cryptographic Record**.

## 1. Passport Identity Chain
Every exportable mineral batch follows an immutable lineage:
`LOT-ID → SAMPLE-ID → REPORT-ID + REVISION`
- **Origin & Concession:** MRPAMA (`АМГТГ`) license code (`MV-` / `XV-`) + verified GeoJSON polygon (`shared/geo/`).
- **Physical Binding (4 Layers):**
  1. Compact, **battery-free passive QR + NFC tag** (NTAG 424 DNA / NTAG 216 inlay + laser-etched QR) locked onto the bulk bag/container seal.
  2. Multi-point **Mass Balance** (mine weighbridge CSV → border scale → buyer receiving weight).
  3. **Three-Party Ed25519 Cross-Signing:** Mine Operator + Renewable Energy Provider (OLOLT I-REC/PPA) + Independent ISO/IEC 17025 Assay Lab (SGS-IMME / ALS UB).
  4. **Mobile App GPS Telemetry:** GPS is intentionally moved out of the physical tag (eliminating battery cost and -35°C Gobi winter failure) into the **Flutter Mobile App** (online live tracking + local SQLite checkpoint buffering when 4G drops).

## 2. Compact Offline QR/NFC Payload (<200 Bytes)
- Encoded in **CBOR** + **Ed25519 signature (64B)** + **signer public key/ID (32B)** + minimal claims (`lot_id`, `mv_license`, `effective_rev`, `payload_sha256_prefix`, `issued_at`) — total **< 200 bytes**.
- **Offline Verification (0 Mbps):** Offline verification requires a previously trusted cached matching revision. It cannot establish a newer revision or fresh revocation state; reconnect before making an approval decision.

## 3. Revision State Machine (`latest_revision` vs. `effective_revision`)
- `Draft` → `SignedByMine` → `EnergyAttached` → `LabVerified (Rev N)` → `ExportApproved` | `Disputed` | `Voided`.
- Superseding a lab report never deletes prior history: `latest_revision` increments while `effective_revision` only advances after valid ISO 17025 auditor Ed25519 sign-off. Conflicts freeze `effective_revision` and block the Export Decision Gate.

## 4. Role-Scoped Visibility When Scanning QR / NFC
| Scanner Role | What They See & Do |
| :--- | :--- |
| **Public (No Login)** | Public provenance badge (`LOT-ID`, `MV-`, Verified/Voided, `effective_revision`, I-REC carbon badge, 1-byte PDF verifier). **Zero driver PII or commercial prices.** |
| **`DRIVER` (Жолооч)** | Own driver/vehicle profile, assigned `LOT-ID`, seal handoff confirmation, route GPS checkpoints (Mobile/Web/Desktop). |
| **`MINE_OPERATOR`** | Lot creation, weighbridge CSV, seal binding, dispatch sign-off. |
| **`ENERGY_PROVIDER`** | Scope 2 I-REC / PPA certificate binding & Ed25519 signing. |
| **`LAB_AUDITOR`** | Assay PDF upload, Gemini API extraction review (Screen 17), Ed25519 certification & revision issuance. |
| **`CUSTOMS_BUYER`** | Full `GS1 EPCIS 2.0` / `RMI EMRT 2.11` / `EU Battery Passport` dossier, 1-Byte PDF Tamper Verifier, Export Decision Gate. |
| **`SECURITY_ADMIN`** | Org/DID key rotation, 7-column Hash-Chained Audit Log, sync conflict resolution. |

## 5. Off-Chain Encryption & Event-Driven On-Chain Anchor
- Sensitive PDFs and commercial pricing are encrypted off-chain via per-file **AES-256-GCM** envelope encryption (DEK wrapped by server KMS KEK, fresh 12-byte nonce + AAD).
- Only a 32-byte **SHA-256** commitment + `effective_revision` is anchored **event-driven** (never per-block) on BNB Testnet / Anvil.

## 6. Deep-Verified Hardware, COSE, GeoJSON & Compliance Specs (Pool 3 · v7.0)
- **Passive NFC Tag (`NTAG 424 DNA` vs. `NTAG 216`):**
  - Use **NXP NTAG 424 DNA** (`NT4H2421Tx` TagTamper): SUN/SDM generates an AES-128 CMAC (16 hex chars) + 24-bit monotonic `SDMReadCtr` on every tap, stopping static UID cloning (which defeats NTAG 216) ([NXP AN12196](https://www.nxp.com/docs/en/application-note/AN12196.pdf)).
  - **Mongolian Gobi Winter Rule (-35°C to -40°C):** NTAG 424 DNA silicon is rated **-25°C to +70°C operating** (-55°C storage). Because RF coupling can fail below -25°C, **every physical tag MUST be dual-carrier**: NTAG 424 DNA inlay + laser-etched `<200B Ed25519+CBOR` Base45 QR code on the tag face ([NTAG 424x Security Target](http://www.commoncriteriaportal.org/files/epfiles/SecurityTargetLite_MF2DL_MF2ID_NTAG42x(Tf)_v1.0.pdf)).
- **Compact `<200B` COSE_Sign1 QR (RFC 9052 / RFC 9864 / RFC 9285):**
  - Use **COSE `alg = -19` (Ed25519)** per [RFC 9864](https://www.rfc-editor.org/info/rfc9864/) (Oct 2025, deprecating `-8`; accept both `-19` and `-8` on verify).
  - Wire budget: Tag+Array (2B) + Protected Header (5B) + Unprotected `kid` (1–11B) + Payload Header (2B) + Ed25519 Sig (66B) = **76–86B overhead**, leaving **114–124B** for CBOR claims (≤200B binary → **≤300 Base45 chars**, QR Version 10–11 Alphanumeric at ECC M).
- **GS1 EPCIS 2.0 & GeoJSON RFC 7946:**
  - `ObjectEvent` (`ADD`/`OBSERVE`) + `TransformationEvent` (`inputQuantityList`/`outputQuantityList`), timezone `"+08:00"`.
  - MRPAMA `cmcs.mrpam.gov.mn` ArcGIS polygons store exterior rings CW; `shared/geo/` MUST reproject to WGS 84 (`[lon, lat]`, 6 decimals) and **rewind exterior rings to CCW** per [RFC 7946 §3.1.6](https://datatracker.ietf.org/doc/html/rfc7946).
- **EU Battery Passport (Feb 18, 2027) & RMI EMRT 2.11:**
  - Mandatory launch counts across 71 EC fields: **46 EV, 49 LMT, 31 Industrial (>2 kWh)**; 8 fields deferred under Reg (EU) 2025/1561 (due diligence moved to Aug 18, 2027; carbon footprint pending delegated act) ([EC Battery DPP FAQ](https://single-market-economy.ec.europa.eu/single-market/digital-product-passport/eu-digital-product-passport-faq-batteries_en); [DigiProd Pass 71 Fields](https://digiprodpass.com/blogs/battery-passport-guidance-2-0-the-71-data-points-explained)).
  - QR syntax: **ISO/IEC 15459** via GS1 Digital Link URI (`/01/{GTIN}/21/{SERIAL}` or `/8004/{GIAI}`).
