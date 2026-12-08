import { z } from 'zod';

export const challengePath = '/api/v1/auth/remote-ws';
export const streamPath = '/api/v1/auth/remote-sse';
export const clientLabel = 'MineraProof Web';
export const windowMs = 60_000;

const challengeMessage = z.object({
  type: z.literal('CHALLENGE'),
  jti: z.string().uuid(),
  matchCode: z.string().regex(/^\d{3}$/),
  // Axum sends the 16-byte nonce as unpadded base64url (22 chars); accept the
  // legacy hex form too so older proxies and fixtures keep working.
  nonce: z.string().regex(/^(?:[A-Za-z0-9_-]{22}|[0-9a-f]{32})$/),
  expiresAt: z.string().refine((value) => Number.isFinite(Date.parse(value))),
});
export type Challenge = z.infer<typeof challengeMessage>;

const messages = z.discriminatedUnion('type', [
  challengeMessage,
  // Axum mints a 32-byte ticket as unpadded base64url (43 chars); keep the
  // legacy 64-hex form for older fixtures.
  z.object({ type: z.literal('TICKET'), jti: z.string().uuid(), ticket: z.string().regex(/^(?:[A-Za-z0-9_-]{43}|[0-9a-f]{64})$/i) }),
  z.object({ type: z.literal('EXPIRED') }),
  z.object({ type: z.literal('ERROR') }),
]);

export function readMessage(raw: string) {
  if (raw.length > 16 * 1024) return null;
  try {
    const parsed = messages.safeParse(JSON.parse(raw));
    return parsed.success ? parsed.data : null;
  } catch {
    return null;
  }
}

export function mobileQrPayload(challenge: Challenge, deadline: number) {
  // Map the Axum WebSocket DTO to the Android scanner's challenge DTO.
  return JSON.stringify({
    jti: challenge.jti,
    nonce: challenge.nonce,
    match_code: challenge.matchCode,
    expires_at_ms: deadline,
    target_client: clientLabel,
  });
}

export async function readEventStream(signal: AbortSignal, onMessage: (data: string) => void) {
  const query = new URLSearchParams({ targetClient: 'WEB', desktopFingerprint: clientLabel });
  const response = await fetch(`${streamPath}?${query}`, {
    headers: { Accept: 'text/event-stream' }, credentials: 'omit', cache: 'no-store', redirect: 'error', signal,
  });
  if (!response.ok || !response.body || !response.headers.get('Content-Type')?.startsWith('text/event-stream')) {
    throw new Error('SSE transport unavailable');
  }
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let pending = '';
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      pending += decoder.decode(value, { stream: true });
      const frames = pending.split(/\r?\n\r?\n/);
      pending = frames.pop() ?? '';
      if (pending.length > 16 * 1024) throw new Error('Invalid SSE frame');
      for (const frame of frames) {
        const data = frame.split(/\r?\n/).filter((line) => line.startsWith('data:'));
        if (data.length) onMessage(data.map((line) => line.slice(5).replace(/^ /, '')).join('\n'));
      }
    }
  } finally {
    await reader.cancel().catch(() => undefined);
    reader.releaseLock();
  }
}
