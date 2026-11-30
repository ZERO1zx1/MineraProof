import { NextResponse } from "next/server";
import { jsonProxy, rejectCrossSite, upstreamJson } from "@/lib/server-api";

export async function POST(request: Request) {
  const rejected = rejectCrossSite(request);
  if (rejected) return rejected;
  const body = await request.json().catch(() => null);
  if (
    !body ||
    typeof body.bootstrap_token !== "string" ||
    typeof body.email !== "string" ||
    typeof body.password !== "string"
  ) {
    return NextResponse.json(
      { code: "INVALID_BOOTSTRAP_REQUEST" },
      { status: 400 },
    );
  }
  const upstream = await upstreamJson("/api/v1/auth/bootstrap", body).catch(
    () => null,
  );
  if (!upstream)
    return NextResponse.json(
      { code: "AUTH_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  return jsonProxy(upstream);
}
