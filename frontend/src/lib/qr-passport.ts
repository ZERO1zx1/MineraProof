import { decode, encode, type DecodeOptions } from "cborg";
import { verifyAsync } from "@noble/ed25519";
import { toHex } from "./crypto-jcs";
import { passportCode } from "./passport-code";

const ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
const options: DecodeOptions = {
  strict: true, useMaps: true, rejectDuplicateMapKeys: true, rejectInvalidUtf8: true,
  allowIndefinite: false, allowBigInt: false, allowUndefined: false,
};
const MAX_TIMESTAMP = 253402300799;

function base45Bytes(raw: string): Uint8Array {
  if (raw.length < 2 || raw.length > 300 || raw.length % 3 === 1) throw new Error("QR_FORMAT");
  const bytes: number[] = [];
  for (let i = 0; i < raw.length; i += 3) {
    const a = ALPHABET.indexOf(raw[i]), b = ALPHABET.indexOf(raw[i + 1]);
    const hasThird = i + 2 < raw.length;
    const c = hasThird ? ALPHABET.indexOf(raw[i + 2]) : 0;
    const value = a + 45 * b + 2025 * c;
    if (a < 0 || b < 0 || c < 0 || value > (hasThird ? 65535 : 255)) throw new Error("QR_FORMAT");
    if (hasThird) bytes.push(value >> 8);
    bytes.push(value & 255);
  }
  return Uint8Array.from(bytes);
}

export function isLotCode(value: string): boolean {
  return value.startsWith("MN-") && passportCode(value) === value;
}

function parseQr(raw: string) {
  const bytes = base45Bytes(raw);
  if (bytes.length > 200 || bytes[0] !== 0xd2) throw new Error("QR_FORMAT");
  const packet: unknown = decode(bytes.subarray(1), options);
  if (!Array.isArray(packet) || packet.length !== 4) throw new Error("QR_FORMAT");
  const [headers, unprotected, payload, signature] = packet;
  if (
    !(headers instanceof Uint8Array) || !(unprotected instanceof Map) ||
    !(payload instanceof Uint8Array) || !(signature instanceof Uint8Array) || signature.length !== 64
  ) throw new Error("QR_FORMAT");
  const protectedMap: unknown = decode(headers, options);
  if (!(protectedMap instanceof Map) || protectedMap.size !== 1 ||
      ![-19, -8].includes(protectedMap.get(1))) throw new Error("QR_FORMAT");
  const claims: unknown = decode(payload, options);
  if (!(claims instanceof Map) || claims.size !== 5) throw new Error("QR_FORMAT");
  const [lot, license, revision, prefix, issuedAt] = [1, 2, 3, 4, 5].map((k) => claims.get(k));
  if (
    typeof lot !== "string" || !isLotCode(lot) ||
    typeof license !== "string" || !license.startsWith("MV-") || passportCode(license) !== license ||
    !Number.isSafeInteger(revision) || revision < 0 || revision > 2_147_483_647 ||
    !(prefix instanceof Uint8Array) || prefix.length !== 16 ||
    !Number.isSafeInteger(issuedAt) || issuedAt < 0 || issuedAt > MAX_TIMESTAMP
  ) throw new Error("QR_FORMAT");
  return { lot, license, revision: revision as number, prefix, issuedAt: issuedAt as number, headers, payload, signature };
}

export interface PublicQrTrust {
  lot_code: string;
  mv_license: string;
  revision: number;
  revision_sha256: string;
  lot_status: string;
  revision_state: string;
  public_key_ed25519: string;
  key_registered_at: string | null;
  key_revoked_at: string | null;
}

export type VerifiedQr = { lot: string; revision: number; revisionState: string; lotState: string };

export async function checkSignedQr(
  raw: string,
  resolve: (lot: string, revision: number) => Promise<PublicQrTrust>,
  now = Date.now(),
): Promise<VerifiedQr> {
  const p = parseQr(raw);
  const trust = await resolve(p.lot, p.revision);
  if (trust.lot_code !== p.lot || trust.mv_license !== p.license || trust.revision !== p.revision ||
      typeof trust.revision_state !== "string" || typeof trust.lot_status !== "string" ||
      !/^[0-9a-f]{64}$/i.test(trust.revision_sha256) ||
      !trust.revision_sha256.toLowerCase().startsWith(toHex(p.prefix)) ||
      !/^[A-Za-z0-9_-]{43}=?$/.test(trust.public_key_ed25519)) throw new Error("QR_TRUST");
  const issued = p.issuedAt * 1000;
  const registered = trust.key_registered_at ? Date.parse(trust.key_registered_at) : NaN;
  const revoked = trust.key_revoked_at ? Date.parse(trust.key_revoked_at) : null;
  if (!Number.isFinite(registered) || (revoked !== null && !Number.isFinite(revoked)) ||
      issued > now + 300_000 || issued < registered - 300_000 || (revoked !== null && issued >= revoked))
    throw new Error("QR_TRUST");
  const key = Uint8Array.from(atob(trust.public_key_ed25519.replace(/-/g, "+").replace(/_/g, "/")), (x) => x.charCodeAt(0));
  const signed = encode(["Signature1", p.headers, new Uint8Array(0), p.payload]);
  if (key.length !== 32 || !await verifyAsync(p.signature, signed, key, { zip215: false }))
    throw new Error("QR_TRUST");
  return { lot: p.lot, revision: p.revision, revisionState: trust.revision_state, lotState: trust.lot_status };
}
