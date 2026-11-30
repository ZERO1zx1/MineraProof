# Module 9 — `backend/ai-assistant/` (Gemini API + RAG Service)

**Zero-code specification.** Strictly decoupled stateless microservice that provides AI-assisted document parsing and compliance Q&A without holding any cryptographic signing keys.

## Responsibilities
1. **Assay PDF Extraction (`POST /internal/extract-assay`):**
   - Accepts an authorized lab PDF stream from `doc-parser`.
   - Calls **Gemini API** (`gemini-2.5-flash` / `gemini-3-flash`) with `response_mime_type: "application/json"` and strict `LabAssayExtractionSchema`.
   - Returns structured draft values + per-field confidence scores to **Screen 17 (Lab PDF Parser Review)**.
2. **Compliance & Passport Q&A (`POST /ai/compliance-qa`):**
   - Grounded RAG over a specific `lot_id`'s verified passport snapshot + `RMI EMRT 2.11`, `EU Battery Passport`, `IFRS S2`, and `EU CBAM` rulesets.
   - Outputs concise Mongolian/English readiness gaps and remediation steps.

## Hard Security Rules
- **No Signing Authority:** Never imports `trust-core` private keys or `chain-anchor` wallet keys.
- **No Unverified Auto-Publish:** All AI-extracted assay fields remain in `DRAFT_AI_PARSED` state until explicitly approved and Ed25519-signed by a human ISO 17025 Lab Auditor.
- **Zero Local GPU Requirement:** Pure HTTPS client to Google Gemini API; runs on any minimal Node/Python serverless or container instance.
