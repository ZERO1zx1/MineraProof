import { describe, expect, it } from "vitest";
import { classifyPdf, type PdfRegistry } from "./pdf-commitment";

const registry: PdfRegistry = {
  lotCode: "MN-CU-2026-0001",
  truncated: false,
  items: [
    { revision: 2, sha256: "b".repeat(64), state: "VERIFIED" },
    { revision: 1, sha256: "a".repeat(64), state: "SUPERSEDED" },
  ],
};
describe("PDF revision matching", () => {
  it("distinguishes current, superseded and mismatched files", () => {
    expect(classifyPdf("b".repeat(64), registry)).toEqual({ state: "VERIFIED", revision: 2 });
    expect(classifyPdf("a".repeat(64), registry)).toEqual({ state: "SUPERSEDED", revision: 1 });
    expect(classifyPdf("c".repeat(64), registry)).toEqual({ state: "TAMPERED" });
  });
  it("never reactivates the old version when the replacement is voided", () => {
    const after = { ...registry, items: [{ ...registry.items[0], state: "VOID" as const }, registry.items[1]] };
    expect(classifyPdf("b".repeat(64), after)).toEqual({ state: "VOID", revision: 2 });
    expect(classifyPdf("a".repeat(64), after)).toEqual({ state: "SUPERSEDED", revision: 1 });
  });
  it("does not assert a mismatch when the response is incomplete", () => {
    expect(classifyPdf("c".repeat(64), { ...registry, truncated: true })).toEqual({ state: "UNKNOWN" });
    expect(classifyPdf("c".repeat(64), { ...registry, items: [] })).toEqual({ state: "UNKNOWN" });
  });
});
