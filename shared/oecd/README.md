# `shared/oecd/` — OECD Due Diligence, RMI EMRT 2.11 & EU Battery Passport Field Mapping (v9.0)

## 1. OECD Due Diligence Guidance (5-Step Alignment)
| OECD Step | Sub-Requirement | MineraProof Control Point |
| :--- | :--- | :--- |
| **Step 1.A** | Adopt Annex II supply chain policy | Stored & hash-linked on `organizations` profile |
| **Step 1.B** | Internal senior accountability | `SECURITY_ADMIN` + `LAB_AUDITOR` named DID keys |
| **Step 1.C** | Chain-of-custody transparency system | `LOT → SAMPLE → REPORT + REV` + passive NTAG 424 DNA / `<200B` QR |
| **Step 1.D** | Supplier engagement & contract terms | Buyer/Mine digital sign-off in `lot_revisions` |
| **Step 1.E** | Grievance & early-warning mechanism | Immutable `messenger-service` + Screen 18 Escalation Center |
| **Step 4** | Independent 3rd-party audit at pinch points | Independent ISO/IEC 17025 lab (SGS-IMME / ALS UB) Ed25519 cross-sign + read-only Audit Bundle |

## 2. RMI EMRT v2.11 Mandatory Field Mapping (Released Apr 17, 2026)
- **Covered Minerals (6):** Cobalt, **Copper**, Natural Graphite, **Lithium**, Natural Mica, Nickel ([RMI EMRT](https://www.responsiblemineralsinitiative.org/reporting-templates/emrt/)).
- **Declaration Tab `(*)` Fields:** `Company Name`, `Declaration Scope` (`A. Company` / `B. Product` / `C. User defined`), `Contact Name/Email/Phone`, `Authorizer Name/Email`, `Date of Completion` (`DD-MMM-YYYY`), Mineral Questions Q1–Q7 (Q2 `Yes` mandates Q3–Q7 + Smelter List), Company Due Diligence Questions A–G.
- **Smelter & Mine List Tabs:** `Metal (*)`, `Smelter Look-up (*)` (or `"Smelter Not Listed"` + manual `Smelter Name` & `Smelter Country`), plus `Mine List` mapped from `lots.mv_license` + `concession_geojson`.

## 3. EU Battery Passport (Reg EU 2023/1542 Art. 77 · Mandatory Feb 18, 2027)
- **QR Carrier Syntax:** ISO/IEC 15459 via **GS1 Digital Link URI** (`/01/{GTIN}/21/{SERIAL}` or `/8004/{GIAI}`).
- **71 Data Points Access Tiers (Annex XIII):**
  - Points **1–45**: `PUBLIC` (identification, weight, chemistry, CRMs >0.1% w/w, EU DoC).
  - Points **46–49**: Legitimate interest / Authorities (cathode/anode composition, dismantling, safety).
  - Point **50**: Notified bodies & Authorities only (compliance test reports).
  - Points **51–71**: Legitimate interest (dynamic State of Health / SOCE / usage).
- **Launch Deferrals (Reg EU 2025/1561 Omnibus IV):** 8 fields deferred past Feb 18, 2027 (Due Diligence Point 19 postponed to **Aug 18, 2027**; Carbon Footprint Points 17–18 awaiting Commission delegated act; Recycled Content Points 20–23 later under Art. 8). Compliance RAG (`gemini-4-hydrogen`) MUST flag these as deferred rather than fabricating formulas.
