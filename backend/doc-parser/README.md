# `backend/doc-parser/` — Binary Validation, Shadow-Attack Defense, CSV & EPCIS Pipeline (Python FastAPI · v9.0)

## 1. Service Endpoints (Internal Only — Called by `api-gateway`)
- `POST /internal/validate-pdf` — Accepts raw uploaded PDF bytes (`<= 50 MB`).
- `POST /internal/validate-weighbridge-csv` — Validates bulk weighbridge CSV files for Tauri Desktop 4-stage import.
- `POST /internal/export-epcis` — Compiles a verified lot + revision chain into GS1 EPCIS 2.0 JSON-LD.
- `POST /internal/export-emrt` — Exports verified Copper/Lithium lot data into RMI EMRT v2.11 schema rows.

## 2. PDF Security & Shadow-Attack Checks (`SEC-PDF-01`)
1. **Header Check:** First 5 bytes MUST equal `%PDF-`; reject encrypted or corrupted PDFs (`422 INVALID_PDF`).
2. **Incremental Update / Shadow-Attack Detection:** Scan all `%%EOF` offsets and any embedded `/ByteRange` arrays. If non-whitespace bytes exist after the signed/certified byte range or multiple conflicting `/Root` revisions alter displayed tables, return `422 PDF_SHADOW_ATTACK_DETECTED` and log to `audit-service`.
3. **Raw SHA-256 Digest:** Compute exact raw-file `SHA-256` before forwarding to `backend/ai-assistant/` (`gemini-3.5-flash-lite`), guaranteeing the hash matches browser WebCrypto `crypto.subtle.digest('SHA-256', buf)` bit-for-bit.

## 3. Weighbridge CSV Validation Rules
- Required columns: `ticket_no`, `truck_plate`, `gross_kg`, `tare_kg`, `net_kg`, `weighed_at_utc`, `mv_license`.
- Deterministic checks: canonical decimal weights only (no exponent/sign/precision drift), `gross_kg > tare_kg`, `abs((gross_kg - tare_kg) - net_kg) <= 1.0`, valid Mongolian plate regex, valid ISO-8601 timestamp.
- Returns `{ valid_rows[], error_rows: [{ row_index, column, code, message }], error_csv_b64 }` for partial import and downloadable errors. Desktop requests `include_review_rows` and sends `row_edits` keyed by the original CSV line number. The parser revalidates edited rows before the desktop queues them.

## 4. Hard Security Invariant
- `doc-parser` NEVER signs, approves, or mutates `effective_revision`.
