# `frontend/src/types/` — Strict TypeScript Domain & API Type Definitions (v9.0)

## 1. Role & Auth Contracts (`roles.ts`, `auth.ts`)
- `UserRole`: `'MINE_OPERATOR' | 'DRIVER' | 'ENERGY_PROVIDER' | 'LAB_AUDITOR' | 'CUSTOMS_BUYER' | 'SECURITY_ADMIN'`
- `AuthContext`: `{ userId: string; role: UserRole; orgId: string; exp: number }`
- `OtpChannel`: `'RESEND_EMAIL' | 'SENDSMS_MN'`
- `RemoteAuthFrame`: Discriminated union for WebSocket frames (`hello`, `init`, `nonce_proof`, `pending_remote_init`, `pending_ticket`, `pending_login`, `heartbeat`, `heartbeat_ack`).

## 2. Role-Scoped Passport DTOs (`passport.ts`)
- **Numeric Precision Rule:** All tonnage, moisture %, Cu %, and `tCO2e` fields MUST be typed as `string` (never `number`) to satisfy RFC 8785 cross-language signing precision.
- `PublicPassportDto`: `{ lotCode: string; mvLicense: string; effectiveRevision: number; status: RevisionState; labPdfSha256: string | null; irecCertId: string | null; anchorTxHash: string | null; concessionGeoJson: GeoJsonPolygon }` — **strictly omits driver PII & commercial price**.
- `DriverLotDto`: Extends `PublicPassportDto` with `{ driverUserId: string; vehiclePlate: string; sealUidNtag424: string | null; checkpoints: GpsCheckpointDto[] }` — **strictly omits `commercialPriceUsd`**.
- `AuthorizedLotDto`: Extends `DriverLotDto` for authorized roles (`MINE_OPERATOR`, `LAB_AUDITOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN`) with `latestRevision`, `revisions[]`, `epcisEvents[]`, `emrtSummary`.

## 3. Revision, Audit, Sync & AI HITL Contracts
- `RevisionState`: `'DRAFT' | 'SIGNED_PENDING_SYNC' | 'QUEUED_FOR_ANCHOR' | 'ANCHOR_SUBMITTED' | 'ANCHORED_EFFECTIVE' | 'SUPERSEDED' | 'REVOKED'`
- `AuditLog7Col`: `{ seq: number; createdAt: string; actorId: string; role: UserRole; eventType: string; lotId: string | null; revNum: number | null; sourceClient: 'ANDROID_APK' | 'TAURI_DESKTOP' | 'WEB_PORTAL' | 'CHAIN_WORKER'; prevHash: string; currHash: string; sigValid: boolean; chainStatus: 'LINKED' | 'GENESIS' | 'BROKEN_CHAIN' }`
- `SyncBarState`: `'online' | 'reconnecting' | 'offline-local' | 'resyncing' | 'error-needs-action'`
- `LabAssayFieldDraft`: `{ key: string; label: string; value: string | null; unit: string | null; box2d: [number, number, number, number] | null; pageNumber: number; status: 'OK' | 'AMBER_WARNING' | 'USER_CONFIRMED'; warningReason?: string }`
## 4. Contract-Inside-Passport Types (`contract.ts`)
- `MilestoneCode`: `'LOT_SEALED' | 'GPS_TRANSIT_VERIFIED' | 'IREC_ATTACHED' | 'ASSAY_SIGNED' | 'EXPORT_GATE_CLEARED'`
- `MilestoneStatus`: `'PENDING' | 'IN_PROGRESS' | 'COMPLETED' | 'OVERDUE' | 'DISPUTED'`
- `ContractMilestoneDto`: `{ id: string; assignedRole: UserRole; milestoneCode: MilestoneCode; dueAtUtc: string | null; completedAtUtc: string | null; evidenceSigHash: string | null; status: MilestoneStatus }`
- `ContractSummaryDto` (for `DRIVER`, `ENERGY_PROVIDER`, `LAB_AUDITOR`): `{ contractId: string; contractRefCode: string; status: string; milestones: ContractMilestoneDto[] }` — **strictly omits commercial terms & pricing**.
- `ContractFullDto` (for `MINE_OPERATOR`, `CUSTOMS_BUYER`, `SECURITY_ADMIN`): Extends `ContractSummaryDto` with `{ sellerOrgId: string; buyerOrgId: string; contractPdfSha256: string | null; termsJcsSha256: string; sellerSig: string; buyerSig: string | null }`.
