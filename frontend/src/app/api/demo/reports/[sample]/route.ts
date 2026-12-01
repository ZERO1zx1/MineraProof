import { API_ORIGIN } from "@/lib/server-api";
import { stageDemoEnabled } from "@/lib/stage-demo";

const files = new Set(["original", "current", "mismatch"]);

export async function GET(_request: Request, { params }: { params: Promise<{ sample: string }> }) {
  const { sample } = await params;
  const headers = { "cache-control": "no-store" };
  if (!stageDemoEnabled() || !files.has(sample)) {
    return new Response(null, { status: 404, headers });
  }
  try {
    const upstream = await fetch(`${API_ORIGIN}/api/v1/demo/reports/${sample}`, {
      cache: "no-store", redirect: "error", signal: AbortSignal.timeout(5_000),
    });
    if (upstream.status === 404) return new Response(null, { status: 404, headers });
    if (!upstream.ok || !upstream.body || upstream.headers.get("content-type") !== "application/pdf") {
      return new Response(null, { status: 502, headers });
    }
    return new Response(upstream.body, { headers: { ...headers, "content-type": "application/pdf" } });
  } catch {
    return new Response(null, { status: 503, headers });
  }
}
