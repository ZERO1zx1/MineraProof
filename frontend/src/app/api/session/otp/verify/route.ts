import { NextResponse } from "next/server";
import {
  jsonProxy,
  rejectCrossSite,
  setSessionCookies,
  upstreamJson,
  type TokenBundle,
} from "@/lib/server-api";

export async function POST(request: Request) {
  const rejected = rejectCrossSite(request);
  if (rejected) return rejected;
  const body = await request.json().catch(() => null);
  if (
    !body ||
    typeof body.challenge_id !== "string" ||
    typeof body.code_6digit !== "string"
  ) {
    return NextResponse.json(
      { code: "INVALID_OTP_VERIFICATION" },
      { status: 400 },
    );
  }
  const upstream = await upstreamJson("/api/v1/auth/verify-otp", body).catch(
    () => null,
  );
  if (!upstream)
    return NextResponse.json(
      { code: "AUTH_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  if (!upstream.ok) return jsonProxy(upstream);
  const bundle = (await upstream.json()) as TokenBundle;
  const response = NextResponse.json(
    { role: bundle.role, org_id: bundle.org_id },
    { headers: { "cache-control": "no-store" } },
  );
  setSessionCookies(response, bundle, request);
  return response;
}
