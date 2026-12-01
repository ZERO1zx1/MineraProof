import { NextResponse } from "next/server";
import { API_ORIGIN } from "@/lib/server-api";
import { passportCode } from "@/lib/passport-code";
import type { PublicQrTrust } from "@/lib/qr-passport";

export async function GET(_request: Request, { params }: { params: Promise<{ lotCode: string; revision: string }> }) {
  const { lotCode, revision } = await params;
  const headers = { "cache-control": "no-store" };
  if (!lotCode.startsWith("MN-") || passportCode(lotCode) !== lotCode ||
      !/^(0|[1-9][0-9]{0,9})$/.test(revision) || Number(revision) > 2_147_483_647) {
    return NextResponse.json({ code: "INVALID_QR_LOCATOR" }, { status: 400, headers });
  }
  try {
    const upstream = await fetch(`${API_ORIGIN}/api/v1/public/qr-trust/${lotCode}/${revision}`, {
      cache: "no-store", redirect: "error", signal: AbortSignal.timeout(6000),
    });
    if (!upstream.ok) {
      return NextResponse.json({ code: "QR_TRUST_UNAVAILABLE" }, { status: upstream.status === 404 ? 404 : 503, headers });
    }
    const data = await upstream.json() as PublicQrTrust;
    return NextResponse.json({
      lot_code: data.lot_code, mv_license: data.mv_license, revision: data.revision,
      revision_sha256: data.revision_sha256, public_key_ed25519: data.public_key_ed25519,
      lot_status: data.lot_status, revision_state: data.revision_state,
      key_registered_at: data.key_registered_at, key_revoked_at: data.key_revoked_at,
    } satisfies PublicQrTrust, { headers });
  } catch {
    return NextResponse.json({ code: "QR_TRUST_UNAVAILABLE" }, { status: 503, headers });
  }
}
