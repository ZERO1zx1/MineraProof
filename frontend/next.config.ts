import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  images: { unoptimized: true },
  poweredByHeader: false,
  reactStrictMode: true,
  async headers() {
    const api = new URL(
      process.env.NEXT_PUBLIC_API_BASE_URL || "http://127.0.0.1:8080",
    );
    const localHttp =
      api.protocol === "http:" &&
      ["127.0.0.1", "localhost", "[::1]"].includes(api.hostname);
    const localStack = localHttp && process.env.MINERAPROOF_ALLOW_LOOPBACK_HTTP === "true";
    const connectSources = ["'self'", "https://challenges.cloudflare.com"];
    if (localHttp || api.protocol === "https:") {
      connectSources.push(`${localHttp ? "ws" : "wss"}://${api.host}`);
    }
    const tileOrigin = process.env.NEXT_PUBLIC_MAPTILER_KEY ? " https://api.maptiler.com" : "";
    if (tileOrigin) connectSources.push(tileOrigin.trim());
    const csp = [
      "default-src 'self'",
      "base-uri 'self'",
      "object-src 'none'",
      "frame-ancestors 'none'",
      "form-action 'self'",
      "script-src 'self' 'unsafe-inline' https://challenges.cloudflare.com",
      "style-src 'self' 'unsafe-inline'",
      `img-src 'self' data: blob:${tileOrigin}`,
      `font-src 'self' data:${tileOrigin}`,
      `connect-src ${connectSources.join(" ")}`,
      "frame-src https://challenges.cloudflare.com",
      "worker-src 'self' blob:",
      ...(localStack ? [] : ["upgrade-insecure-requests"]),
    ].join("; ");
    return [
      {
        source: "/(.*)",
        headers: [
          { key: "Content-Security-Policy", value: csp },
          ...(localStack ? [] : [{
            key: "Strict-Transport-Security",
            value: "max-age=63072000; includeSubDomains; preload",
          }]),
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "X-Frame-Options", value: "DENY" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
          {
            key: "Permissions-Policy",
            value: "camera=(self), geolocation=(), microphone=()",
          },
          {
            key: "Cross-Origin-Opener-Policy",
            value: "same-origin-allow-popups",
          },
        ],
      },
    ];
  },
};

export default nextConfig;
