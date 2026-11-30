import { type NextRequest, NextResponse } from "next/server";
import {
  clearSessionCookies,
  rejectCrossSite,
  upstreamJson,
} from "@/lib/server-api";

export async function POST(request: NextRequest) {
  const rejected = rejectCrossSite(request);
  if (rejected) return rejected;
  const refreshToken = request.cookies.get("mp_refresh")?.value;
  if (refreshToken) {
    await upstreamJson("/api/v1/auth/logout", {
      refresh_token: refreshToken,
    }).catch(() => null);
  }
  const response = NextResponse.json(
    { ok: true },
    { headers: { "cache-control": "no-store" } },
  );
  clearSessionCookies(response, request);
  return response;
}
