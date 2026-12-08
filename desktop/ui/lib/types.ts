export type SyncState = "ONLINE" | "RECONNECTING" | "OFFLINE_LOCAL" | "RESYNCING" | "ERROR_NEEDS_ACTION";

export type Screen =
  | "login"
  | "overview"
  | "verify"
  | "weighbridge"
  | "audit"
  | "profile"
  | "settings";

export interface UserSession {
  accessToken: string;
  refreshToken: string;
  passportId: string;
  role: string;
  fullName: string;
  expiresAt: string;
}

export interface LotRow {
  lotCode: string;
  status: "DRAFT" | "ACTIVE" | "HOLD" | "APPROVED" | "BLOCKED" | "VOIDED";
  currHash: string;
  netWmt: number;
  truckPlate: string;
  revision: number;
  updatedAt: string;
}

export interface ActiveSession {
  id: string;
  clientType: "DESKTOP" | "MOBILE" | "WEB";
  deviceLabel: string;
  createdAt: string;
  lastSeenAt?: string;
  current?: boolean;
}
