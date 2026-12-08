import { describe, expect, it } from 'vitest';
import { mobileQrPayload, readMessage } from './protocol';

const challenge = {
  type: 'CHALLENGE' as const,
  jti: 'c4aa4582-005f-4dca-9cf6-e2a087a16443',
  matchCode: '042',
  nonce: 'AQIDBAUGBwgJCgsMDQ4PEA',
  expiresAt: '2026-12-01T12:30:00Z',
};

describe('remote login messages', () => {
  it('preserves a leading zero and the exact expiry in the Android QR format', () => {
    const deadline = Date.parse(challenge.expiresAt);
    expect(readMessage(JSON.stringify(challenge))).toEqual(challenge);
    expect(JSON.parse(mobileQrPayload(challenge, deadline))).toEqual({
      jti: challenge.jti,
      nonce: challenge.nonce,
      match_code: '042',
      expires_at_ms: deadline,
      target_client: 'MineraProof Web',
    });
  });

  it('accepts the uppercase ticket frame emitted by Axum', () => {
    const ticket = { type: 'TICKET', jti: challenge.jti, ticket: 'a'.repeat(43) };
    expect(readMessage(JSON.stringify(ticket))).toEqual(ticket);
    const legacy = { type: 'TICKET', jti: challenge.jti, ticket: 'a'.repeat(64) };
    expect(readMessage(JSON.stringify(legacy))).toEqual(legacy);
  });

  it.each([
    { ...challenge, matchCode: 42 },
    { ...challenge, matchCode: '12' },
    { ...challenge, expiresAt: 'invalid' },
    { type: 'TICKET', jti: challenge.jti, ticket: 'invalid' },
  ])('rejects an invalid frame', (message) => {
    expect(readMessage(JSON.stringify(message))).toBeNull();
  });
});
