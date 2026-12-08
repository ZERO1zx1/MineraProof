import { afterEach, describe, expect, it, vi } from 'vitest';
import { sha256, sha256Fallback } from './sha256';

const encoder = new TextEncoder();
const vectors = [
  ['', 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'],
  ['abc', 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'],
  ['abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq', '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1'],
  ['a'.repeat(1_000_000), 'cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0'],
] as const;

afterEach(() => vi.unstubAllGlobals());

describe('FIPS 180-4 SHA-256', () => {
  it('matches WebCrypto and the golden digests for standard test vectors', async () => {
    expect(globalThis.crypto.subtle).toBeDefined();
    for (const [message, expected] of vectors) {
      const bytes = encoder.encode(message);
      expect(sha256Fallback(bytes)).toBe(expected);
      expect(await sha256(bytes)).toBe(expected);
    }
  });

  it.each([1, 55, 56, 63, 64, 65, 119, 120, 256, 1025])('handles a %i-byte binary view with a nonzero offset', async (size) => {
    const buffer = Uint8Array.from({ length: size + 3 }, (_, index) => (index * 97) % 256);
    const view = buffer.subarray(1, 1 + size);
    expect(sha256Fallback(view)).toBe(await sha256(view));
  });

  it('automatically falls back when the browser provides no SubtleCrypto', async () => {
    vi.stubGlobal('crypto', {});
    expect(await sha256(encoder.encode('abc'))).toBe(vectors[1][1]);
  });
});
