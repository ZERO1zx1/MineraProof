import { invoke } from "@tauri-apps/api/core";
import { fetch as tauriFetch } from "@tauri-apps/plugin-http";

export const DEFAULT_API_BASE = "http://127.0.0.1:8080";

export function getApiBase(): string {
  return localStorage.getItem("mineraproof.apiBaseUrl") || DEFAULT_API_BASE;
}

export function setApiBase(url: string) {
  localStorage.setItem("mineraproof.apiBaseUrl", url);
}

export async function apiFetch<T = unknown>(
  path: string,
  init: { method?: string; body?: unknown; token?: string; idempotencyKey?: string } = {},
): Promise<{ status: number; ok: boolean; data: T | null; text: string }> {
  const base = getApiBase().replace(/\/$/, "");
  const url = `${base}${path}`;
  const headers: Record<string, string> = { "Content-Type": "application/json" };
  if (init.token) headers["Authorization"] = `Bearer ${init.token}`;
  if (init.idempotencyKey) headers["Idempotency-Key"] = init.idempotencyKey;

  // Rust-side HTTP via @tauri-apps/plugin-http (no browser fetch).
  const res = await tauriFetch(url, {
    method: init.method || "GET",
    headers,
    body: init.body ? JSON.stringify(init.body) : undefined,
  });
  const text = await res.text();
  let data: T | null = null;
  try { data = text ? JSON.parse(text) as T : null; } catch { data = null; }
  return { status: res.status, ok: res.ok, data, text };
}

export async function invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}
