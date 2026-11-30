# `frontend/src/hooks/` — Hook boundary

The current portal keeps session/role orchestration in route handlers and page components; this directory currently contains documentation only. The API/BFF remains the security boundary, so a future hook must never be treated as authorization.

## 1. Authentication & Role Hooks
- Session behavior currently lives in `frontend/src/lib/server-api.ts`, BFF routes, and `role-portal.tsx`; logout calls server-side refresh-family revocation before clearing cookies.
- `useRoleGuard(allowedRoles: UserRole[])`: Redirects unauthorized users to their role home route and hides restricted navigation items (UX guard only; API & Postgres RLS enforce true security).
- Remote approval is implemented by the Tauri client and the Rust WebSocket endpoint. There is no browser SSE fallback.

## 2. Cryptographic & Verification Hooks
- `useLocalPdfHash()`: Instantiates a dedicated Web Worker (`pdfHash.worker.ts`), verifies `window.isSecureContext && Boolean(crypto?.subtle)`, checks `%PDF-` header and `<= 250 MB` cap, runs `crypto.subtle.digest('SHA-256', buf)`, and returns `{ status, hexHash, elapsedMs, fileSizeBytes, error }`.
- Passport PDF verification is implemented in `frontend/src/components/pdf-verifier.tsx` and requires an authoritative same-origin passport hash/status.

## 3. Sync, Realtime & AI Hooks
- `useSyncStatus()`: Tracks the 5-state sync machine (`online | reconnecting | offline-local | resyncing | error-needs-action`), exposes `pendingCount`, `conflicts[]`, and `triggerManualSync()`.
- Messaging is persisted through the API and mobile/desktop outboxes; Supabase Realtime is not required for correctness.
- AI compliance calls remain server-side and provider-gated; the portal does not expose a client-side Gemini key.
