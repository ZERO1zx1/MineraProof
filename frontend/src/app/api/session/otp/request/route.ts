import { NextResponse } from "next/server";
import { jsonProxy, rejectCrossSite, upstreamJson } from "@/lib/server-api";

export async function POST(request: Request) {
  const rejected = rejectCrossSite(request);
  if (rejected) return rejected;
  const body = await request.json().catch(() => null);
  if (
    !body ||
    typeof body.target !== "string" ||
    typeof body.turnstile_token !== "string"
  ) {
    return NextResponse.json({ code: "INVALID_OTP_REQUEST" }, { status: 400 });
  }
  const target = body.target.trim().normalize("NFC");
  const channel = target.startsWith("+976") ? "SENDSMS_MN" : "RESEND_EMAIL";
  const upstream = await upstreamJson("/api/v1/auth/request-otp", {
    channel,
    target,
    turnstile_token: body.turnstile_token,
  }).catch(() => null);
  if (!upstream)
    return NextResponse.json(
      { code: "AUTH_UPSTREAM_UNAVAILABLE" },
      { status: 502 },
    );
  return jsonProxy(upstream);
}
