import { type NextRequest, NextResponse } from "next/server";
import { API_ORIGIN, clearSessionCookies, jsonProxy } from "@/lib/server-api";

export async function GET(request: NextRequest) {
  const token = request.cookies.get("mp_access")?.value;
  if (!token)
    return NextResponse.json({ code: "SESSION_REQUIRED" }, { status: 401 });
  const upstream = await fetch(`${API_ORIGIN}/api/v1/auth/me`, {
    headers: { accept: "application/json", authorization: `Bearer ${token}` },
    cache: "no-store",
    signal: AbortSignal.timeout(10_000),
  }).catch(() => null);
  if (!upstream)
    return NextResponse.json(
      { code: "AUTH_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  if (upstream.status === 401) {
    const response = NextResponse.json(
      { code: "SESSION_EXPIRED" },
      { status: 401 },
    );
    clearSessionCookies(response, request);
    return response;
  }
  return jsonProxy(upstream);
}
