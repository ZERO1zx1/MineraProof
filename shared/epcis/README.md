# `shared/epcis/` — GS1 EPCIS 2.0 JSON-LD Complete Mineral Lot Schema (v9.0)

## 1. Envelope & Context
Every exported traceability dossier wraps events in an `EPCISDocument` (aligned with UNTP `DigitalTraceabilityEvent`):
- `"@context": ["https://ref.gs1.org/standards/epcis/2.0.0/epcis-context.jsonld"]`
- `"type": "EPCISDocument"`, `"schemaVersion": "2.0"`, `"creationDate": "2026-11-29T08:00:00+08:00"`
- All Mongolian field timestamps use `eventTimeZoneOffset: "+08:00"`.

## 2. `ObjectEvent` Field Mapping (Mine Dispatch / Border / Assay)
| Field | Required | Mineral Lot Value Example |
| :--- | :--- | :--- |
| `type` | Yes | `"ObjectEvent"` |
| `eventTime` | Yes | `"2026-11-29T09:15:00+08:00"` |
| `eventTimeZoneOffset` | Yes | `"+08:00"` |
| `action` | Yes | `"ADD"` (mine commissioning) / `"OBSERVE"` (weighbridge, border, lab) |
| `epcList` | Conditional | `["urn:epc:id:giai:8650001.NTAG424_04A1B2C3D4E5F6"]` (physical seal) |
| `quantityList` | Conditional | `[{"epcClass": "urn:epc:class:lgtin:8650001.cu_conc.MN-CU-2026-0001", "quantity": 1000.0, "uom": "TNE"}]` |
| `bizStep` | Yes | `"commissioning"` / `"shipping"` / `"inspecting"` / `"receiving"` |
| `disposition` | Yes | `"active"` / `"in_transit"` / `"conformant"` / `"non_conformant"` |
| `readPoint` | Yes | `{"id": "urn:mrpam:mine:MV-000000:weighbridge-01"}` |
| `bizLocation` | Yes | `{"id": "urn:mrpam:concession:MV-000000"}` |
| `ilmd` | On `ADD` | `{"cuGradePct": "22.35", "moisturePct": "8.40", "mvLicense": "MV-000000"}` |
| `certificationInfo` | Optional | `["https://mineraproof.mn/verify/sha256/<lab_pdf_sha256>"]` |
| `sensorElementList` | Optional | GPS coordinates + ambient temperature metadata |

## 3. `TransformationEvent` Field Mapping (Concentrating / Lot Split / Blending)
- **Omits `action`** (inputs are consumed, outputs are created).
- Uses `inputQuantityList` → `outputQuantityList` + unique `transformationID` so split shipments at Gashuunsukhait or Erdenet maintain 100% auditable mass balance.
- **CBV 2.0 Event Hash Rule:** `recordTime`, `eventID`, `type`, `errorDeclaration`, and `certificationInfo` are excluded from GS1's Event Hash ID; MineraProof signs the full RFC 8785 JCS passport payload separately in `trust-core`.
