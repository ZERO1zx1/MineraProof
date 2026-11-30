# `mobile/lib/screens/` — Industrial 9:16 Mobile Screen Specifications (v9.0)

## Global Layout Rules (Redmi Note 12 Pro 6.67" FHD+ AMOLED)
- **Bottom 40% Thumb Zone:** All primary action buttons (`56–64 dp` height, `>= 12–16 dp` spacing).
- **Top 60% Read-Only Telemetry:** Camera viewfinder, Lot ID, tonnage, GPS lock accuracy, and persistent **Sync Status Pill** (`Synced • 0` | `Offline • N queued` | `N failed • Retry`).
- **Zero Raw JSON:** Human-readable labels, status icons + text (never color alone).

## Complete Screen Inventory
1. `login_screen.dart` — Gmail / `+976` phone + Password + OTP request/verify screen.
2. `biometric_unlock_screen.dart` (Screen 20) — Side-mounted fingerprint unlock for Keystore Ed25519 signing key.
3. `mine_home_screen.dart` (Screen 09) — Role-adaptive home: `MINE_OPERATOR` dispatch queue vs. `DRIVER` assigned-haul cards with active GPS indicator.
4. `field_lot_entry_screen.dart` (Screen 10) — Zero-typing lot entry, `MV-` selector, live GPS lock (`±m`), physical seal bind, bottom `64 dp` `Sign & Seal` CTA.
5. `qr_nfc_scanner_screen.dart` (Screen 11 & 23) — Live CameraX QR + NFC reader toggle; instant green `VERIFIED` or high-contrast crimson `TAMPERED / INVALID SIGNATURE` bottom sheet.
6. `lot_detail_timeline_screen.dart` (Screen 22) — Revision timeline (`effective_revision`), per-row `QUEUED_LOCAL`/`SYNCED_CHAIN` chips, and offline Lot Messenger tab (Screen 12).
7. `sync_queue_screen.dart` (Screen 21) — Outbox inspection, `409 SYNC_CONFLICT` diff view, manual sync trigger.
8. `desktop_approval_sheet.dart` — Anti-quishing sheet showing Desktop OS, IP, **3-digit match code**, 60s countdown, `Approve with Fingerprint` (`56 dp`) vs. `Deny` (`56 dp`).
