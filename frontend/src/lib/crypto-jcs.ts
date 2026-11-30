import canonicalize from "canonicalize";
import { verifyAsync } from "@noble/ed25519";

export const PASSPORT_DOMAIN = new TextEncoder().encode(
  "MineraProof-Passport-v1:",
);

export function normalizeIngress<T>(value: T): T {
  if (typeof value === "string") return value.normalize("NFC") as T;
  if (Array.isArray(value)) return value.map(normalizeIngress) as T;
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, child]) => [
        key.normalize("NFC"),
        normalizeIngress(child),
      ]),
    ) as T;
  }
  if (
    typeof value === "number" &&
    (!Number.isFinite(value) ||
      Object.is(value, -0) ||
      (Number.isInteger(value) && !Number.isSafeInteger(value)))
  ) {
    throw new TypeError("Non-interoperable number in signable payload");
  }
  return value;
}

export function canonicalBytes(value: unknown): Uint8Array {
  const encoded = canonicalize(value);
  if (encoded === undefined)
    throw new TypeError("Value is not valid RFC 8785 JSON");
  return new TextEncoder().encode(encoded);
}

export async function sha256(bytes: Uint8Array): Promise<Uint8Array> {
  const owned = new Uint8Array(bytes.byteLength);
  owned.set(bytes);
  return new Uint8Array(await crypto.subtle.digest("SHA-256", owned.buffer));
}

export function toHex(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join(
    "",
  );
}

export async function passportSigningMessage(
  value: unknown,
): Promise<Uint8Array> {
  const digest = await sha256(canonicalBytes(value));
  const message = new Uint8Array(PASSPORT_DOMAIN.length + digest.length);
  message.set(PASSPORT_DOMAIN);
  message.set(digest, PASSPORT_DOMAIN.length);
  return message;
}

export async function verifyPassport(
  value: unknown,
  signature: Uint8Array,
  publicKey: Uint8Array,
): Promise<boolean> {
  return verifyAsync(
    signature,
    await passportSigningMessage(value),
    publicKey,
    { zip215: false },
  );
}
