import "server-only";

import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { API_ORIGIN } from "@/lib/server-api";
import type { UserRole } from "@/types/passport";

export type SessionIdentity = {
  user_id: string;
  role: UserRole;
  org_id: string | null;
};

export async function requireRole(
  expected: UserRole,
): Promise<SessionIdentity> {
  const token = (await cookies()).get("mp_access")?.value;
  if (!token) redirect("/login");
  const response = await fetch(`${API_ORIGIN}/api/v1/auth/me`, {
    headers: { accept: "application/json", authorization: `Bearer ${token}` },
    cache: "no-store",
    signal: AbortSignal.timeout(10_000),
  }).catch(() => null);
  const identity: SessionIdentity | null = response?.ok
    ? ((await response.json()) as SessionIdentity)
    : response?.status === 401
      ? identityFromExpiredAccessToken(token)
      : null;
  if (!identity) redirect("/login");
  if (identity.role !== expected) redirect(roleRoute(identity.role));
  return identity;
}

function identityFromExpiredAccessToken(token: string): SessionIdentity | null {
  // This fallback controls UI routing only. The BFF still validates the JWT at
  // the API and rotates the HttpOnly refresh token before returning any data.
  try {
    const payload = JSON.parse(
      Buffer.from(token.split(".")[1], "base64url").toString("utf8"),
    ) as { sub?: string; role?: UserRole; org_id?: string };
    if (!payload.sub || !payload.role || !VALID_ROLES.has(payload.role))
      return null;
    return {
      user_id: payload.sub,
      role: payload.role,
      org_id: payload.org_id || null,
    };
  } catch {
    return null;
  }
}

const VALID_ROLES = new Set<UserRole>([
  "MINE_OPERATOR",
  "DRIVER",
  "ENERGY_PROVIDER",
  "LAB_AUDITOR",
  "CUSTOMS_BUYER",
  "SECURITY_ADMIN",
]);

function roleRoute(role: UserRole) {
  return (
    (
      {
        MINE_OPERATOR: "/mine",
        DRIVER: "/driver",
        ENERGY_PROVIDER: "/energy",
        LAB_AUDITOR: "/lab",
        CUSTOMS_BUYER: "/buyer",
        SECURITY_ADMIN: "/admin",
      } as const
    )[role] || "/login"
  );
}
