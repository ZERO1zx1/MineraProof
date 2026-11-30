import { describe, expect, it } from "vitest";
import { encode, rfc8949EncodeOptions } from "cborg";
import vectors from "../../../fixtures/crypto/canonical_vectors.json";
import { canonicalBytes, normalizeIngress } from "./crypto-jcs";

describe("RFC 8785 parity gates", () => {
  it.each(vectors.jcs)("$name", ({ input, encoded }) => {
    expect(
      new TextDecoder().decode(canonicalBytes(JSON.parse(input))),
    ).toBe(encoded);
  });

  it("rejects unsafe numeric values", () => {
    expect(() =>
      normalizeIngress({ value: Number.MAX_SAFE_INTEGER + 1 }),
    ).toThrow();
    expect(() => normalizeIngress({ value: -0 })).toThrow();
  });
});

describe("RFC 8949 parity gates", () => {
  it.each(vectors.cbor)("$name", ({ entries, encoded_hex }) => {
    const map = new Map(entries.map(([key, value]) => [key, value]));
    expect(Buffer.from(encode(map, rfc8949EncodeOptions)).toString("hex")).toBe(encoded_hex);
  });
});
