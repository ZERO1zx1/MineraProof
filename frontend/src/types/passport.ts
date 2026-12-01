export type RevisionState =
  | "DRAFT"
  | "SIGNED_PENDING_SYNC"
  | "QUEUED_FOR_ANCHOR"
  | "ANCHOR_SUBMITTED"
  | "ANCHORED_EFFECTIVE"
  | "SUPERSEDED"
  | "REVOKED"
  | "VOIDED"
  | "DISPUTED";

export interface PublicPassportDto {
  lotCode: string;
  mvLicense: string;
  effectiveRevision: number;
  status: RevisionState;
  labPdfSha256: string | null;
  irecCertId: string | null;
  anchorTxHash: string | null;
  revocationAnchorStatus?: "QUEUED" | "SUBMITTED" | "CONFIRMED" | "NEEDS_REVIEW" | "LOCAL_ONLY" | null;
  revocationTxHash?: string | null;
  revocationChainId?: number | null;
  concessionGeoJson: GeoJsonPolygon;
  completedMilestones: number;
  totalMilestones: number;
  isSynthetic: boolean;
}

export type GeoJsonPolygon =
  | { type: "Polygon"; coordinates: number[][][] }
  | { type: "MultiPolygon"; coordinates: number[][][][] };

export type UserRole =
  | "MINE_OPERATOR"
  | "DRIVER"
  | "ENERGY_PROVIDER"
  | "LAB_AUDITOR"
  | "CUSTOMS_BUYER"
  | "SECURITY_ADMIN";
