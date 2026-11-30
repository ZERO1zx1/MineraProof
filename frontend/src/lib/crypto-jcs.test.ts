import { describe, expect, it } from "vitest";
import { canonicalBytes, normalizeIngress } from "./crypto-jcs";

describe("RFC 8785 parity gates", () => {
  it("sorts by UTF-16 code units", () => {
    expect(
      new TextDecoder().decode(canonicalBytes({ "😀": 1, "\uE000": 2 })),
    ).toBe('{"😀":1,"":2}');
  });

  it("rejects unsafe numeric values", () => {
    expect(() =>
      normalizeIngress({ value: Number.MAX_SAFE_INTEGER + 1 }),
    ).toThrow();
    expect(() => normalizeIngress({ value: -0 })).toThrow();
  });
});
