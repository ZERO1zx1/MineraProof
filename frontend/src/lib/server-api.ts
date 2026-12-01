import "server-only";

import { NextResponse } from "next/server";
import { requestOrigin, secureSessionCookie } from "@/lib/request-origin";

export const API_ORIGIN = (
  process.env.API_BASE_URL ||
  process.env.NEXT_PUBLIC_API_BASE_URL ||
  "http://127.0.0.1:8080"
).replace(/\/$/, "");

export type TokenBundle = {
  access_token: string;
  refresh_token: string;
  expires_in_sec: number;
  role: string;
  org_id?: string | null;
};

function localHttpEnabled() {
  return process.env.MINERAPROOF_ALLOW_LOOPBACK_HTTP === "true";
}

function originFor(request: Request) {
  return requestOrigin(request, localHttpEnabled(), process.env.MINERAPROOF_WEB_ORIGIN);
}

export function jsonProxy(upstream: Response) {
  return new NextResponse(upstream.body, {
    status: upstream.status,
    headers: {
      "content-type":
        upstream.headers.get("content-type") || "application/json",
      "cache-control": "no-store",
    },
  });
}

export function setSessionCookies(response: NextResponse, bundle: TokenBundle, request: Request) {
  const secure = secureSessionCookie(originFor(request), localHttpEnabled(), request.headers.get("host"));
  response.cookies.set("mp_access", bundle.access_token, {
    httpOnly: true,
    secure,
    sameSite: "strict",
    path: "/",
    // Keep the opaque JWT cookie long enough for the BFF to observe a backend
    // 401 and rotate the HttpOnly refresh token. The JWT itself still expires
    // cryptographically after 15 minutes.
    maxAge: 30 * 24 * 60 * 60,
  });
  response.cookies.set("mp_refresh", bundle.refresh_token, {
    httpOnly: true,
    secure,
    sameSite: "strict",
    // The same-origin BFF needs this cookie to rotate an expired access token.
    // HttpOnly + SameSite=Strict keep it unavailable to application JavaScript
    // and prevent it from being sent cross-site.
    path: "/api",
    maxAge: 30 * 24 * 60 * 60,
  });
}

export function clearSessionCookies(response: NextResponse, request: Request) {
  const secure = secureSessionCookie(originFor(request), localHttpEnabled(), request.headers.get("host"));
  response.cookies.set("mp_access", "", {
    httpOnly: true,
    secure,
    sameSite: "strict",
    path: "/",
    maxAge: 0,
  });
  response.cookies.set("mp_refresh", "", {
    httpOnly: true,
    secure,
    sameSite: "strict",
    path: "/api",
    maxAge: 0,
  });
}

export async function upstreamJson(path: string, body: unknown) {
  return fetch(`${API_ORIGIN}${path}`, {
    method: "POST",
    redirect: "error",
    cache: "no-store",
    headers: { "content-type": "application/json", accept: "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(20_000),
  });
}

export function rejectCrossSite(request: Request) {
  const origin = request.headers.get("origin");
  if (origin && origin !== originFor(request).origin) {
    return NextResponse.json(
      { code: "CROSS_SITE_REQUEST_REJECTED" },
      { status: 403 },
    );
  }
  return null;
}
