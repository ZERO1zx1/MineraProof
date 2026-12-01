const PRIVATE_LOCAL_ORIGINS = new Set(["http://127.0.0.1:8080", "http://localhost:8080"]);
const PUBLIC_DEMO_ORIGIN = "http://127.0.0.1:18080";
const ERROR_ORIGIN = "API хаяг нь HTTPS origin эсвэл зөвшөөрсөн локал хаяг байна. Зам, параметр оруулахгүй.";

export function normalizeApiOrigin(input, { authenticated = false } = {}) {
  const raw = typeof input === "string" ? input.trim() : "";
  if (!/^https?:\/\/[^/?#@\\\s]+\/?$/i.test(raw)) throw new Error(ERROR_ORIGIN);
  let url;
  try { url = new URL(raw); } catch { throw new Error(ERROR_ORIGIN); }
  if (url.username || url.password || url.pathname !== "/" || url.search || url.hash) {
    throw new Error(ERROR_ORIGIN);
  }
  if (url.protocol === "https:" || PRIVATE_LOCAL_ORIGINS.has(url.origin)) return url.origin;
  if (!authenticated && url.origin === PUBLIC_DEMO_ORIGIN) return url.origin;
  throw new Error(ERROR_ORIGIN);
}

export function normalizeUuid(value) {
  const uuid = typeof value === "string" ? value.trim().toLowerCase() : "";
  if (!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(uuid)) {
    throw new Error("Багцын UUID буруу байна.");
  }
  return uuid;
}

export function apiTarget(origin, path) {
  const base = normalizeApiOrigin(origin);
  if (!(path === "/healthz" || /^\/api\/v1\/(?!\/)/.test(path)) || /[\\#\s]/.test(path)) {
    throw new Error("INVALID_API_PATH");
  }
  const target = new URL(path, base);
  if (target.pathname !== path.split("?")[0] || target.origin !== base || (target.pathname !== "/healthz" && !target.pathname.startsWith("/api/v1/"))) {
    throw new Error("INVALID_API_PATH");
  }
  if (base === PUBLIC_DEMO_ORIGIN && target.pathname !== "/healthz"
      && !target.pathname.startsWith("/api/v1/public/")) {
    throw new Error("PUBLIC_DEMO_READ_ONLY");
  }
  return target.href;
}

export function remoteSocketTarget(origin) {
  const base = normalizeApiOrigin(origin, { authenticated: true });
  const url = new URL(apiTarget(base, "/api/v1/auth/remote-ws"));
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  return url.href;
}

export function nativeApiFetch(nativeFetch, origin, path, init = {}) {
  // The Tauri HTTP plugin interprets 0 as Policy::none(). Enforce at
  // the native boundary, including password, remote ticket and refresh calls.
  return nativeFetch(apiTarget(origin, path), { ...init, maxRedirections: 0, credentials: "omit" });
}

function checkedSession(origin, body) {
  if (!body || typeof body.access_token !== "string" || !body.access_token
      || typeof body.refresh_token !== "string" || !body.refresh_token
      || typeof body.role !== "string" || !body.role) throw new Error("INVALID_SESSION_RESPONSE");
  return {
    origin, access_token: body.access_token, refresh_token: body.refresh_token, role: body.role,
    user_id: normalizeUuid(body.user_id),
  };
}

export function sessionKey(origin) {
  return `session-v2:${normalizeApiOrigin(origin, { authenticated: true })}`;
}

export function originAuth({ fetchApi, readSession, writeSession }) {
  const refreshes = new Map();
  async function load(origin, expectedUser) {
    const record = await readSession(origin);
    if (!record || record.origin !== origin) {
      throw new Error("Энэ API хаягт хадгалсан нэвтрэлт байхгүй. Дахин нэвтэрнэ үү.");
    }
    const session = checkedSession(origin, record);
    if (expectedUser && session.user_id !== expectedUser) throw new Error("Багцыг хадгалсан хэрэглэгчээр дахин нэвтэрнэ үү.");
    return session;
  }
  async function sessionIdentity(origin) {
    const { user_id, role } = await load(normalizeApiOrigin(origin, { authenticated: true }));
    return { user_id, role };
  }

  async function saveAuthenticated(origin, body) {
    const base = normalizeApiOrigin(origin, { authenticated: true });
    const record = checkedSession(base, body);
    await writeSession(base, record);
    return record;
  }

  async function refresh(origin, failedAccess, expectedUser) {
    const key = `${origin}:${expectedUser}`;
    if (refreshes.has(key)) return refreshes.get(key);
    const update = (async () => {
      const current = await load(origin, expectedUser);
      // Another request may already have refreshed this token, or the
      // operator may have completed a fresh login while it was in flight.
      if (current.access_token !== failedAccess) return current.access_token;
      const response = await fetchApi(origin, "/api/v1/auth/refresh", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ refresh_token: current.refresh_token }),
      });
      if (!response.ok) throw new Error("Нэвтрэх эрх шинэчлэгдсэнгүй. Дахин нэвтэрнэ үү.");
      const replacement = checkedSession(origin, await response.json());
      if (replacement.user_id !== expectedUser) throw new Error("SESSION_ACCOUNT_CHANGED");
      const saved = await writeSession(origin, replacement, current.refresh_token);
      return saved ? replacement.access_token : (await load(origin, expectedUser)).access_token;
    })();
    refreshes.set(key, update);
    try { return await update; } finally {
      if (refreshes.get(key) === update) refreshes.delete(key);
    }
  }

  async function authorizedFetch(origin, path, init = {}, expectedUser) {
    const base = normalizeApiOrigin(origin, { authenticated: true });
    // Pin origin before any await and check destination before retrieving tokens.
    apiTarget(base, path);
    const { access_token, user_id } = await load(base, expectedUser);
    const send = (token) => {
      const headers = new Headers(init.headers || {});
      headers.set("authorization", `Bearer ${token}`);
      return fetchApi(base, path, { ...init, headers });
    };
    const response = await send(access_token);
    if (response.status !== 401) return response;
    return send(await refresh(base, access_token, user_id));
  }

  return { authorizedFetch, saveAuthenticated, sessionIdentity };
}
