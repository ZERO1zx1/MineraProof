import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const authBody = {
  accessToken: 'old-access', refreshToken: 'old-refresh', sessionId: 'session-one',
  passportId: 'employee-one', role: 'CUSTOMS_BUYER', fullName: 'Example Employee',
};
const expiredResponse = () => Response.json({ code: 'UNAUTHORIZED', message: 'Expired' }, { status: 401 });

describe('first-party API session', () => {
  beforeEach(() => vi.resetModules());
  afterEach(() => vi.unstubAllGlobals());

  it('coalesces concurrent refreshes and keeps credentials out of the public session', async () => {
    const fetcher = vi.fn(async (path: string, init: RequestInit) => {
      if (path.endsWith('/remote-login')) return Response.json(authBody);
      if (path.endsWith('/refresh')) {
        expect(JSON.parse(String(init.body))).toEqual({ refreshToken: 'old-refresh' });
        return Response.json({ ...authBody, accessToken: 'new-access', refreshToken: 'new-refresh' });
      }
      return new Headers(init.headers).get('Authorization') === 'Bearer new-access'
        ? Response.json({ ok: true }) : expiredResponse();
    });
    vi.stubGlobal('fetch', fetcher);
    const { api, exchangeTicket, getSession } = await import('./api');
    await exchangeTicket('server-ticket', 'MineraProof Web', new AbortController().signal);
    expect(getSession()).toMatchObject({ sessionId: authBody.sessionId, userId: authBody.passportId });
    expect(getSession()).not.toHaveProperty('accessToken');
    expect(getSession()).not.toHaveProperty('refreshToken');
    await expect(Promise.all([api('/api/v1/lots'), api('/api/v1/sessions')])).resolves.toEqual([{ ok: true }, { ok: true }]);
    expect(fetcher.mock.calls.filter(([path]) => path.endsWith('/refresh'))).toHaveLength(1);
  });

  it('clears a revoked session and never attaches its bearer token to public calls', async () => {
    const fetcher = vi.fn(async (path: string, init: RequestInit) => {
      if (path.endsWith('/remote-login')) return Response.json(authBody);
      if (path.endsWith('/pdf-hash')) {
        expect(new Headers(init.headers).get('Authorization')).toBeNull();
        expect(init.credentials).toBe('omit');
        return Response.json({ ok: true });
      }
      return expiredResponse();
    });
    vi.stubGlobal('fetch', fetcher);
    const { api, exchangeTicket, getSession } = await import('./api');
    await exchangeTicket('server-ticket', 'MineraProof Web', new AbortController().signal);
    await api('/api/v1/verify/pdf-hash', { method: 'POST', auth: false, json: { pdfSha256: 'a'.repeat(64) } });
    await expect(api('/api/v1/sessions')).rejects.toMatchObject({ status: 401 });
    expect(getSession()).toBeNull();
  });
});
