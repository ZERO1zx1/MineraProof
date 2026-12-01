import { type NextRequest, NextResponse } from "next/server";
import {
  API_ORIGIN,
  clearSessionCookies,
  jsonProxy,
  rejectCrossSite,
  setSessionCookies,
  upstreamJson,
  type TokenBundle,
} from "@/lib/server-api";

const ALLOWED = [
  /^lots$/,
  /^lots\/[0-9a-f-]{36}(?:\/(?:contract(?:\/buyer-sign)?|assign-driver|assign-evidence|energy|assay-parse|assay-sign|export-gate|gps|messages|compliance-question))?$/,
  /^lots\/[0-9a-f-]{36}\/samples(?:\/[A-Z0-9][A-Z0-9._-]{0,79}(?:\/(?:offer|accept|cancel))?)?$/,
  /^lots\/[0-9a-f-]{36}\/gps\/(?:route|assess)$/,
  /^sync\/(?:push|pull)$/,
  /^audit\/(?:logs|verify|export\/[0-9a-f-]{36})$/,
  /^admin\/(?:organizations|users)$/,
  /^admin\/organizations\/[0-9a-f-]{36}\/rotate-key$/,
  /^admin\/sync-conflicts$/,
  /^admin\/sync-conflicts\/[0-9a-f-]{36}\/resolve$/,
  /^admin\/ntag-tags$/,
  /^users\/device-key$/,
  /^tools\/weighbridge\/(?:validate|import)$/,
];

async function proxy(
  request: NextRequest,
  context: RouteContext<"/api/backend/[...path]">,
) {
  const { path } = await context.params;
  const joined = path.join("/");
  if (!ALLOWED.some((pattern) => pattern.test(joined))) {
    return NextResponse.json(
      { code: "BFF_ROUTE_NOT_ALLOWED" },
      { status: 404 },
    );
  }
  if (!["GET", "HEAD"].includes(request.method)) {
    const rejected = rejectCrossSite(request);
    if (rejected) return rejected;
  }
  const token = request.cookies.get("mp_access")?.value;
  if (!token)
    return NextResponse.json({ code: "SESSION_REQUIRED" }, { status: 401 });
  const contentLength = Number(request.headers.get("content-length") || "0");
  const maxBodyBytes = (joined.endsWith("/assay-parse") ? 51 : 50) * 1024 * 1024;
  if (!Number.isFinite(contentLength) || contentLength > maxBodyBytes) {
    return NextResponse.json({ code: "PAYLOAD_TOO_LARGE" }, { status: 413 });
  }
  const target = new URL(
    `/api/v1/${joined}${request.nextUrl.search}`,
    API_ORIGIN,
  );
  const headers = new Headers({
    accept: "application/json",
    authorization: `Bearer ${token}`,
  });
  const contentType = request.headers.get("content-type");
  const idempotency = request.headers.get("idempotency-key");
  if (contentType) headers.set("content-type", contentType);
  if (idempotency) headers.set("idempotency-key", idempotency);
  const body =
    request.method === "GET" || request.method === "HEAD"
      ? undefined
      : await request.arrayBuffer();
  if (body && body.byteLength > maxBodyBytes) {
    return NextResponse.json({ code: "PAYLOAD_TOO_LARGE" }, { status: 413 });
  }
  const fetchUpstream = (accessToken: string) =>
    fetch(target, {
      method: request.method,
      redirect: "error",
      cache: "no-store",
      headers: new Headers(
        [...headers.entries()].map(([key, value]) => [
          key,
          key === "authorization" ? `Bearer ${accessToken}` : value,
        ]),
      ),
      body: body ? body.slice(0) : undefined,
      signal: AbortSignal.timeout(65_000),
    }).catch(() => null);
  let upstream = await fetchUpstream(token);
  if (!upstream)
    return NextResponse.json(
      { code: "API_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  if (upstream.status === 401) {
    const refreshToken = request.cookies.get("mp_refresh")?.value;
    if (refreshToken) {
      const refreshed = await upstreamJson("/api/v1/auth/refresh", {
        refresh_token: refreshToken,
      }).catch(() => null);
      if (refreshed?.ok) {
        const bundle = (await refreshed.json()) as TokenBundle;
        upstream = await fetchUpstream(bundle.access_token);
        if (!upstream)
          return NextResponse.json(
            { code: "API_UPSTREAM_UNAVAILABLE" },
            { status: 502 },
          );
        const response = jsonProxy(upstream);
        setSessionCookies(response, bundle, request);
        return response;
      }
    }
    const response = NextResponse.json(
      { code: "SESSION_EXPIRED" },
      { status: 401 },
    );
    clearSessionCookies(response, request);
    return response;
  }
  return jsonProxy(upstream);
}

export const GET = proxy;
export const POST = proxy;
