// FIPS 180-4 sections 4.2.2, 5.1.1, 5.3.3 and 6.2.
const INITIAL = [
  0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
  0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
] as const;

const ROUND_CONSTANTS = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const BLOCK_BYTES = 64;

function rotateRight(word: number, distance: number): number {
  return (word >>> distance) | (word << (32 - distance));
}

function compress(input: DataView, offset: number, words: Uint32Array, state: Uint32Array): void {
  for (let i = 0; i < 16; i++) {
    words[i] = input.getUint32(offset + i * 4);
  }
  for (let i = 16; i < 64; i++) {
    const first = words[i - 15];
    const second = words[i - 2];
    const sigma0 = rotateRight(first, 7) ^ rotateRight(first, 18) ^ (first >>> 3);
    const sigma1 = rotateRight(second, 17) ^ rotateRight(second, 19) ^ (second >>> 10);
    words[i] = words[i - 16] + sigma0 + words[i - 7] + sigma1;
  }

  let [a, b, c, d, e, f, g, h] = state;
  for (let i = 0; i < 64; i++) {
    const sum0 = rotateRight(a, 2) ^ rotateRight(a, 13) ^ rotateRight(a, 22);
    const sum1 = rotateRight(e, 6) ^ rotateRight(e, 11) ^ rotateRight(e, 25);
    const choice = (e & f) ^ (~e & g);
    const majority = (a & b) ^ (a & c) ^ (b & c);
    const first = h + sum1 + choice + ROUND_CONSTANTS[i] + words[i];
    const second = sum0 + majority;
    h = g;
    g = f;
    f = e;
    e = (d + first) >>> 0;
    d = c;
    c = b;
    b = a;
    a = (first + second) >>> 0;
  }

  state[0] += a;
  state[1] += b;
  state[2] += c;
  state[3] += d;
  state[4] += e;
  state[5] += f;
  state[6] += g;
  state[7] += h;
}

export function sha256Fallback(bytes: Uint8Array): string {
  const state = Uint32Array.from(INITIAL);
  const words = new Uint32Array(64);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const remainderLength = bytes.byteLength % BLOCK_BYTES;
  const tailStart = bytes.byteLength - remainderLength;
  for (let offset = 0; offset < tailStart; offset += BLOCK_BYTES) {
    compress(view, offset, words, state);
  }

  // Only the trailing block needs to be copied for padding.
  const tail = new Uint8Array(remainderLength < 56 ? BLOCK_BYTES : BLOCK_BYTES * 2);
  tail.set(bytes.subarray(tailStart));
  tail[remainderLength] = 0x80;
  const padded = new DataView(tail.buffer);
  const bitLength = bytes.byteLength * 8;
  padded.setUint32(tail.length - 8, Math.floor(bitLength / 0x100000000));
  padded.setUint32(tail.length - 4, bitLength);
  for (let offset = 0; offset < tail.length; offset += BLOCK_BYTES) {
    compress(padded, offset, words, state);
  }

  return Array.from(state, (word) => word.toString(16).padStart(8, '0')).join('');
}

export async function sha256(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) return sha256Fallback(bytes);

  const digest = await subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, '0')).join('');
}
