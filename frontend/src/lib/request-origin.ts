const LOOPBACK_AUTHORITY = /^(?:localhost|127\.0\.0\.1|\[::1\])(?::[0-9]{1,5})?$/i;

export function requestOrigin(request: Request, allowLocalHttp: boolean, publicOrigin?: string): URL {
  if (publicOrigin) return new URL(publicOrigin);
  const url = new URL(request.url);
  const host = request.headers.get("host");
  if (allowLocalHttp && url.protocol === "http:" && host && LOOPBACK_AUTHORITY.test(host)) {
    try { return new URL(`http://${host}`); } catch {}
  }
  return url;
}

export function secureSessionCookie(origin: URL, allowLocalHttp: boolean, host: string | null) {
  return !(
    allowLocalHttp &&
    origin.protocol === "http:" &&
    LOOPBACK_AUTHORITY.test(origin.host) &&
    host?.toLowerCase() === origin.host
  );
}
