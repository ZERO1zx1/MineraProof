# `backend/messenger-service/` — Lot-Scoped Audit Messenger & Escalation Spec (v9.0)

## 1. Data Model (`lot_messages`)
- Columns: `id UUID PK`, `lot_id UUID FK`, `rev_num INT NOT NULL`, `sender_id UUID NULL` (`NULL` for system events), `sender_role TEXT NOT NULL`, `msg_type TEXT CHECK (msg_type IN ('USER_TEXT','SYSTEM_EVENT','ESCALATION_ALERT'))`, `body_nfc TEXT NOT NULL`, `attachment_sha256 CHAR(64) NULL`, `client_idempotency_key UUID UNIQUE`, `created_at TIMESTAMPTZ DEFAULT now()`.
- **Immutability:** Messages are append-only (`NO UPDATE/DELETE`), preserving audit evidence for OECD Step 1.E grievance/escalation tracking.

## 2. Realtime & Offline Wiring
- **Web/Desktop/Mobile Online:** Subscribe to Supabase Realtime channel `lot_messages:lot_id=eq.<uuid>` protected by 6-role RLS (e.g., `DRIVER` sees operational dispatch messages only, never commercial/pricing threads).
- **Direct Connection Rule:** Any Rust backend listener using Postgres `LISTEN/NOTIFY` MUST connect via the direct Postgres URL (bypassing Supavisor transaction pooling).
- **Offline Outbox:** Flutter Mobile queues messages in `drift` SQLite `OfflineMessages` with UUIDv7 `client_idempotency_key` and flushes via `POST /api/v1/lots/:id/messages` on reconnect.

## 3. Automatic System Events & External Escalations
| Trigger Event | System Message Posted | External Alert Channel |
| :--- | :--- | :--- |
| `ASSAY_SIGNED` | `"Lab Auditor signed Rev.N (SHA-256: abcd…)"` | Resend email to Mine & Buyer |
| `TAMPER_DETECTED` | `"CRITICAL: 1-byte PDF tamper detected on Lot X"` | **Resend + SendSMS.mn** (≤70 char Cyrillic) to `SECURITY_ADMIN` & `LAB_AUDITOR` |
| `SYNC_CONFLICT` | `"Offline fork detected (409); awaiting 2-column diff resolution"` | In-app + Resend email |
| `EXPORT_GATE_BLOCK` | `"Export Gate BLOCKED by Buyer/Customs with reason code"` | **Resend + SendSMS.mn** to Mine & Admin |
