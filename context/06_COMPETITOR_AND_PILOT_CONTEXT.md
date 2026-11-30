# 06 — Competitor Landscape & 90-Day Mongolia Pilot Context

## 1. Global Competitor Matrix (2026)
| Platform | Scope | Offline Field Capability | Pricing / Rollout | Core Gap for Mongolia |
| :--- | :--- | :--- | :--- | :--- |
| **MineraProof** | Mine → Concentrate → I-REC → Lab → Customs | **Full** (`Flutter APK` + `<200B Ed25519+CBOR` QR) | $0 90-day pilot; lightweight B2B SaaS | Requires local API integration during pilot |
| **LMEpassport** ([LME](https://www.lme.com/trading/initiatives/lmepassport)) | Refined metal at LME-listed smelters/warehouses only | None (centralized web register) | $10 + $5 / warrant | **Blind to unrefined concentrate**; LME Copper exempt from mandatory CoAs |
| **Minespider** ([Pricing](https://www.minespider.com/battery-passport-pricing)) | Battery & supply chain passports | Not documented (cloud/AWS file storage) | €4,900–€34,500/yr | Cloud/AWS dependency fails in zero-signal South Gobi |
| **Circulor (PROVE)** ([Oracle Case](https://circulor.com/articles/oracle-customer-success-story-update-1)) | Tier-1 EV OEMs, major miners | Infrastructure-heavy (private microwave/IoT) | 18–24 months enterprise rollout | Prohibitive cost, Oracle Cloud lock-in, OEM sponsorship required |
| **Circularise** ([Pricing](https://www.circularise.com/pricing)) | Chemicals, plastics, batteries (ERP SaaS) | None | Modular enterprise quote | Built for downstream SAP/Oracle ERPs, not remote mine-site capture |
| **GBA Battery Passport** ([GBA](https://www.globalbattery.org/battery-passport/)) | Standards & certification consortium | N/A (not capture software) | Membership dues + 3rd-party audits | Penalizes incomplete upstream data with zero-scoring |

## 2. Strategic Positioning
MineraProof does **not** compete head-on with LMEpassport or GBA—it is the **offline-first mine-to-smelter provenance bridge** that captures cryptographically verified Mongolian concentrate data (`GS1 EPCIS 2.0` + `RMI EMRT 2.11`) and feeds cleanly into downstream LMEpassport, OEM ERPs, and EU Battery Passports.

## 3. Concrete 90-Day Mongolia Pilot Partners
1. **OLOLT Center (`cccmdc.mn`) + Desert Solar Power One (Govi Solar, 25.2 MW):** Verify fractional batch-level Scope 2 I-REC cancellations from Mongolia's 148.1 GWh issued pool (99.3% available).
2. **SGS-IMME Mongolia (MNAS TL09) & ALS Geochemistry UB (Webtrieve™):** Pilot SHA-256 + Ed25519 wrapping of real copper concentrate assay PDFs and Gemini API structured extraction with human auditor sign-off.
3. **MNMA (Towards Sustainable Mining — TSM) & MSFA (ТоС Холбоо):** Onboard 1–2 mid-tier Mongolian exporters preparing for 2028 IFRS S2 reporting and green bank financing.
4. **EITI Mongolia & MRPAMA (`cmcs.mrpam.gov.mn`):** Cross-check `MV-` license validity and concession GeoJSON polygons.
