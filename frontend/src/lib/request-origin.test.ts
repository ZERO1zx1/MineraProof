import { expect, test } from "vitest";
import { requestOrigin, secureSessionCookie } from "./request-origin";

test("uses the browser-facing loopback Host for local Compose requests", () => {
  const request = new Request("http://localhost:3000/api/session/login", {
    headers: { host: "127.0.0.1:3000", origin: "http://127.0.0.1:3000" },
  });
  const origin = requestOrigin(request, true);
  expect(origin.origin).toBe(request.headers.get("origin"));
  expect(secureSessionCookie(origin, true, "127.0.0.1:3000")).toBe(false);
  expect(secureSessionCookie(origin, false, "127.0.0.1:3000")).toBe(true);
  expect(secureSessionCookie(origin, true, "external.example")).toBe(true);
});

test("keeps Secure cookies for a configured public origin and untrusted hosts", () => {
  const request = new Request("http://next:3000/api/session/login", {
    headers: { host: "external.example", "x-forwarded-host": "127.0.0.1:3000" },
  });
  const origin = requestOrigin(request, true, "https://portal.example");
  expect(origin.origin).toBe("https://portal.example");
  expect(secureSessionCookie(origin, true, request.headers.get("host"))).toBe(true);
  expect(secureSessionCookie(requestOrigin(request, true), true, request.headers.get("host"))).toBe(true);
});
