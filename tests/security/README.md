# Executable security gates

| Gate | Executable coverage |
| --- | --- |
| SEC-PDF-01 | `backend/doc-parser/tests/test_parser.py` (raw 1-byte hash delta and appended shadow tail) |
| SEC-RBAC-01 | `backend/api-gateway/src/lib.rs::driver_never_receives_commercial_terms` |
| SEC-RBAC-02 | `backend/api-gateway/src/lib.rs::public_passport_redacts_pii_and_price` |
| SEC-SYNC-01 | `backend/api-gateway/src/lib.rs::offline_fork_returns_sync_conflict` and `backend/sync-service` |
| SEC-OTP-01 | `backend/api-gateway/src/security.rs::otp_locks_after_three_attempts_without_oracle` |
| SEC-QR-01 | `backend/api-gateway/src/security.rs::remote_challenge_is_single_use_and_sixty_seconds` |
| JCS UTF-16 | Rust trust-core and TypeScript `crypto-jcs.test.ts` |
| Audit rewrite | `backend/audit-service/src/lib.rs::catches_rewritten_entry` |

Resend/SendSMS.mn delivery and persistent remote-session adapters fail closed until server `.env` and PostgreSQL are supplied; their security state machines are executable without those credentials.
