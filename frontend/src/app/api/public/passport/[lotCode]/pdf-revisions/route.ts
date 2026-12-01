import { type NextRequest, NextResponse } from "next/server";
import { API_ORIGIN, jsonProxy } from "@/lib/server-api";

export async function GET(
  _request: NextRequest,
  context: RouteContext<"/api/public/passport/[lotCode]/pdf-revisions">,
) {
  const { lotCode } = await context.params;
  if (!/^(?:MN-[A-Z]{2}-\d{4}-\d{4}|MV-\d{4,})$/.test(lotCode)) {
    return NextResponse.json({ code: "INVALID_LOT_CODE" }, { status: 400 });
  }
  const upstream = await fetch(
    `${API_ORIGIN}/api/v1/public/passport/${encodeURIComponent(lotCode)}/pdf-revisions`,
    {
      cache: "no-store",
      redirect: "error",
      headers: { accept: "application/json" },
      signal: AbortSignal.timeout(10_000),
    },
  ).catch(() => null);
  if (!upstream)
    return NextResponse.json(
      { code: "API_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  return jsonProxy(upstream);
}
