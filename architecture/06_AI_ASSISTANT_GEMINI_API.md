# 06 · AI Assistant Architecture (Gemini 3.5/4 API + File Search RAG · Pool 5 · v7.0)

## 1. URGENT Model Routing (Dec 1, 2026 Deprecation Safe)
- **`gemini-2.5-flash` is DEPRECATED** and auto-routes to `gemini-3.5-flash-lite` on **December 1, 2026** (breaking `thinking_budget`, `temperature`/`top_p`, and `logprobs`) ([Gemini Deprecations](https://aistudio.google.com/docs/deprecations)).
- **Production Model Routing (Zero Local GPU Workstations):**
  - **Lab COA PDF Extraction:** **`gemini-3.5-flash-lite`** (`$0.30 / $2.50` per 1M tokens, `thinking_level: "minimal"` or `"medium"`, 50% Batch/Flex discount) ([Choosing a Model](https://aistudio.google.com/docs/choosing-a-model)).
  - **Compliance RAG Q&A:** **`gemini-4-hydrogen`** (`$1.50 / $7.50` per 1M, **95% implicit caching** discount for prompts ≥4,096 tokens, cuts fabricated claims >5× by flagging missing context) ([Pricing](https://aistudio.google.com/docs/pricing)).
  - **Calibrated Verification Checks:** **`gemini-decision-1`** (yes/no/score checks over PDFs at **0 output tokens**) ([Decisions API](https://aistudio.google.com/docs/decisions-api)).

## 2. Scanned COA PDF & Structured Output Constraints
- Limits: **50 MB / 1,000 pages** (`<20 MB` inline base64; `20–50 MB` via Files API, 48h TTL). Gemini renders at 288 DPI (`medium` ~560 tok/page, `high` ~1,120 tok/page for dense SGS-IMME / ALS bilingual tables; embedded PDF text is free) ([Document Understanding](https://aistudio.google.com/docs/document-processing)).
- Set `response_mime_type: "application/json"` + flat `response_schema` (short property names, nullable required fields, no `minItems`/`maxItems` on analyte arrays to avoid `400` FSM limits); validate `minLength`/`uniqueItems` in Pydantic/Zod ([Structured Outputs](https://aistudio.google.com/docs/structured-output)).

## 3. Human-in-the-Loop (HITL) Without `logprobs` & Strict Key Separation
- **No `logprobs` on Gemini 3.x/4:** Compute amber warning states via (a) deterministic domain rules (mass-balance, `<` MDL notation, missing `MNAS TL09` ID, unit mismatch) + (b) `gemini-decision-1` legibility checks + (c) normalized `box_2d` `[y0, x0, y1, x1]` (`[0, 1000]`) citation highlights on Screen 17 ([Image Understanding](https://aistudio.google.com/docs/image-understanding)).
- **Integrity UX:** When an auditor edits an AI-extracted value, clear the AI bounding-box badge and stamp `user-confirmed` (auditor ID + timestamp).
- **Zero Signing Key Access:** `backend/ai-assistant/` NEVER touches Ed25519 keys or KMS; human approval binds to the SHA-256 hash of the canonicalized extraction JSON before `trust-core` signs ([arXiv:2608.06130](https://arxiv.org/html/2608.06130v1)).

## 4. Grounded Compliance RAG (`File Search`)
- Use Gemini **File Search** (`models/gemini-embedding-2`, free storage/query embeddings) with `custom_metadata` (`framework`, `version`, `effective_date`) and `file_citation` annotations; never combine `file_search` with `google_search` in the same request ([File Search](https://aistudio.google.com/docs/file-search)).
