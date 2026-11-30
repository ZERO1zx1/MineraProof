import { type NextRequest, NextResponse } from "next/server";
import {
  jsonProxy,
  rejectCrossSite,
  setSessionCookies,
  upstreamJson,
  type TokenBundle,
} from "@/lib/server-api";

export async function POST(request: NextRequest) {
  const rejected = rejectCrossSite(request);
  if (rejected) return rejected;
  const token = request.cookies.get("mp_refresh")?.value;
  if (!token)
    return NextResponse.json(
      { code: "MISSING_REFRESH_TOKEN" },
      { status: 401 },
    );
  const upstream = await upstreamJson("/api/v1/auth/refresh", {
    refresh_token: token,
  }).catch(() => null);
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
