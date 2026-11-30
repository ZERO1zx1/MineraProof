const API_BASE_URL = (
  process.env.NEXT_PUBLIC_API_BASE_URL || "http://127.0.0.1:8080"
).replace(/\/$/, "");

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
  const response = await fetch(`${API_BASE_URL}${path}`, {
    ...init,
    headers: { Accept: "application/json", ...init.headers },
    cache: init.method && init.method !== "GET" ? "no-store" : "no-store",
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
