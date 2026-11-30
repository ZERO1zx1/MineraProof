import "server-only";

import { API_ORIGIN } from "@/lib/server-api";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    public detail?: unknown,
  ) {
    super(code);
  }
}

export async function apiFetch<T>(
  path: string,
  init: RequestInit = {},
): Promise<T> {
  const response = await fetch(`${API_ORIGIN}${path}`, {
    ...init,
    headers: { Accept: "application/json", ...init.headers },
    cache: "no-store",
    signal: init.signal ?? AbortSignal.timeout(10_000),
  });
  if (!response.ok) {
    const body = await response.json().catch(() => ({ code: "HTTP_ERROR" }));
    throw new ApiError(
      response.status,
      body.code || body.detail?.code || "HTTP_ERROR",
      body.detail,
    );
  }
  return response.json() as Promise<T>;
}
