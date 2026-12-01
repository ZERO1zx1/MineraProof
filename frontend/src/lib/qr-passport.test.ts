import { encode } from "cborg";
import { getPublicKeyAsync, signAsync } from "@noble/ed25519";
import { expect, test } from "vitest";
import { checkSignedQr, type PublicQrTrust } from "./qr-passport";

const lot = "MN-CU-2026-0044";
const license = "MV-55444";
const now = Date.UTC(2026, 11, 1, 4, 0);
const epoch = now / 1000;

function base45(bytes: Uint8Array) {
  const alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
  let out = "";
  for (let i = 0; i < bytes.length; i += 2) {
    const pair = i + 1 < bytes.length;
    const value = pair ? bytes[i] * 256 + bytes[i + 1] : bytes[i];
    out += alphabet[value % 45] + alphabet[Math.floor(value / 45) % 45];
    if (pair) out += alphabet[Math.floor(value / 2025)];
  }
  return out;
}

async function fixture() {
  const key = new Uint8Array(32).fill(42);
  const headers = encode(new Map([[1, -19]]));
  const data = encode(new Map<number, unknown>([
    [1, lot], [2, license], [3, 1], [4, new Uint8Array(16).fill(0xab)], [5, epoch],
  ]));
  const signature = await signAsync(encode(["Signature1", headers, new Uint8Array(), data]), key);
  const pack = (sig: Uint8Array) => base45(new Uint8Array([0xd2, ...encode([headers, new Map(), data, sig])]));
  const trust: PublicQrTrust = {
    lot_code: lot, mv_license: license, revision: 1, revision_sha256: "ab".repeat(16) + "cd".repeat(16),
    public_key_ed25519: Buffer.from(await getPublicKeyAsync(key)).toString("base64url"),
    key_registered_at: new Date(now - 86_400_000).toISOString(), key_revoked_at: null,
    lot_status: "ANCHORED_EFFECTIVE", revision_state: "SUPERSEDED",
  };
  return { signature, pack, trust };
}

test("accepts a strict signed COSE locator only against the authoritative revision", async () => {
  const { signature, pack, trust } = await fixture();
  await expect(checkSignedQr(pack(signature), async (id, revision) => {
    expect([id, revision]).toEqual([lot, 1]);
    return trust;
  }, now)).resolves.toEqual({ lot, revision: 1, revisionState: "SUPERSEDED", lotState: "ANCHORED_EFFECTIVE" });
  await expect(checkSignedQr(pack(signature), async () => ({ ...trust, revision: 2 }), now)).rejects.toThrow("QR_TRUST");
  await expect(checkSignedQr(pack(signature), async () => ({ ...trust, key_revoked_at: new Date(now).toISOString() }), now)).rejects.toThrow("QR_TRUST");
  const invalid = new Uint8Array(signature);
  invalid[0] ^= 1;
  await expect(checkSignedQr(pack(invalid), async () => trust, now)).rejects.toThrow("QR_TRUST");
});

test("rejects malformed, oversize and arbitrary locator text without requesting the registry", async () => {
  const never = async () => { throw new Error("unexpected registry request"); };
  for (const raw of ["?", "A".repeat(301), "000", "https://elsewhere.invalid/passport/MN-CU-2026-0044"]) {
    await expect(checkSignedQr(raw, never, now)).rejects.toThrow("QR_FORMAT");
  }
});
