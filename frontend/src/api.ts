import { z } from 'zod';

const sessionResponse = z.object({
  accessToken: z.string().min(1),
  refreshToken: z.string().min(1),
  passportId: z.string().min(1),
  sessionId: z.string().min(1),
  role: z.string().min(1),
  fullName: z.string().min(1),
  orgId: z.string().optional(),
  contractNo: z.string().optional(),
});

type Credentials = z.infer<typeof sessionResponse>;
export type Session = Omit<Credentials, 'accessToken' | 'refreshToken' | 'passportId'> & { userId: string };

export class ApiError extends Error {
  constructor(readonly status: number, readonly code: string, message: string, readonly details?: unknown) {
    super(message);
    this.name = 'ApiError';
  }
}

let credentials: Credentials | null = null;
let session: Session | null = null;
let rotating: { previous: Credentials; promise: Promise<Credentials> } | undefined;
const sessionListeners = new Set<() => void>();

export const getSession = () => session;
export function subscribeSession(listener: () => void) {
  sessionListeners.add(listener);
  return () => { sessionListeners.delete(listener); };
}

function setCredentials(next: Credentials | null) {
  credentials = next;
  if (next && session?.sessionId === next.sessionId && session.role === next.role &&
      session.fullName === next.fullName && session.orgId === next.orgId && session.contractNo === next.contractNo) return;
  session = next ? {
    userId: next.passportId,
    sessionId: next.sessionId,
    role: next.role,
    fullName: next.fullName,
    orgId: next.orgId,
    contractNo: next.contractNo,
  } : null;
  sessionListeners.forEach((listener) => listener());
}

type Options<T> = {
  method?: 'GET' | 'POST' | 'DELETE' | 'PATCH' | 'PUT';
  json?: unknown;
  auth?: boolean;
  signal?: AbortSignal;
  schema?: z.ZodType<T>;
};

export function websocketUrl(path: string): URL {
  const url = new URL(path, window.location.origin);
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  return url;
}

const errorBody = z.object({ code: z.string(), message: z.string(), details: z.unknown().optional() });

async function request<T>(path: string, options: Options<T>, accessToken?: string): Promise<T> {
  // Vite and the LAN web server proxy this namespace to the private API.
  if (!path.startsWith('/api/v1/') || path.includes('\\')) {
    throw new ApiError(0, 'INVALID_PATH', 'Invalid API path');
  }
  const headers = new Headers({ Accept: 'application/json' });
  if (options.json !== undefined) headers.set('Content-Type', 'application/json');
  if (accessToken) headers.set('Authorization', `Bearer ${accessToken}`);
  const timeout = AbortSignal.timeout(15_000);
  const signal = options.signal ? AbortSignal.any([options.signal, timeout]) : timeout;

  let response: Response;
  try {
    response = await fetch(path, {
      method: options.method ?? 'GET',
      body: options.json === undefined ? undefined : JSON.stringify(options.json),
      credentials: 'omit',
      cache: 'no-store',
      redirect: 'error',
      headers,
      signal,
    });
  } catch (error) {
    if (options.signal?.aborted) throw error;
    throw new ApiError(0, 'UNAVAILABLE', 'The private server did not respond');
  }

  const data: unknown = await response.json().catch(() => undefined);
  if (!response.ok) {
    const result = errorBody.safeParse(data);
    const body = result.success ? result.data : undefined;
    throw new ApiError(response.status, body?.code ?? 'HTTP_ERROR', body?.message ?? `HTTP ${response.status}`, body?.details);
  }
  if (!options.schema) return data as T;
  const parsed = options.schema.safeParse(data);
  if (!parsed.success) throw new ApiError(response.status, 'INVALID_RESPONSE', 'The server returned an unexpected response');
  return parsed.data;
}

function refresh(previous: Credentials): Promise<Credentials> {
  if (rotating?.previous === previous) return rotating.promise;
  const promise = request('/api/v1/auth/refresh', {
    method: 'POST',
    json: { refreshToken: previous.refreshToken },
    schema: sessionResponse,
  }).then((next) => {
    if (credentials !== previous || next.sessionId !== previous.sessionId || next.passportId !== previous.passportId) {
      throw new ApiError(401, 'SESSION_CHANGED', 'The session has changed');
    }
    const updated = { ...previous, ...next };
    setCredentials(updated);
    return updated;
  }).catch((error: unknown) => {
    if (credentials === previous && error instanceof ApiError && [401, 403].includes(error.status)) {
      setCredentials(null);
    }
    throw error;
  }).finally(() => {
    if (rotating?.previous === previous) rotating = undefined;
  });
  rotating = { previous, promise };
  return promise;
}

export async function api<T = unknown>(path: string, options: Options<T> = {}): Promise<T> {
  if (options.auth === false) return request(path, options);
  const previous = credentials;
  if (!previous) throw new ApiError(401, 'UNAUTHENTICATED', 'Sign in to continue');
  try {
    return await request(path, options, previous.accessToken);
  } catch (error) {
    if (!(error instanceof ApiError) || error.status !== 401 || options.signal?.aborted) throw error;
    const current = credentials;
    // A request from an old identity must never replay under a different login.
    if (current?.sessionId !== previous.sessionId) throw error;
    const next = current === previous ? await refresh(previous) : current;
    if (credentials !== next) throw error;
    try {
      return await request(path, options, next.accessToken);
    } catch (retryError) {
      if (credentials === next && retryError instanceof ApiError && retryError.status === 401) setCredentials(null);
      throw retryError;
    }
  }
}

export async function exchangeTicket(ticket: string, desktopFingerprint: string, signal: AbortSignal) {
  const next = await request('/api/v1/auth/remote-login', {
    method: 'POST', json: { ticket, desktopFingerprint }, schema: sessionResponse, signal,
  });
  if (!signal.aborted) setCredentials(next);
}

export async function signOut() {
  const current = credentials;
  if (!current) return;
  try {
    await api(`/api/v1/sessions/${encodeURIComponent(current.sessionId)}`, { method: 'DELETE' });
  } catch (error) {
    if (!(error instanceof ApiError) || ![401, 404].includes(error.status)) throw error;
  }
  if (credentials?.sessionId === current.sessionId) setCredentials(null);
}
