import { expect, test } from "vitest";
import { passportCode } from "./passport-code";

test("normalizes a public lot code or license, but rejects paths and invalid lengths", () => {
  expect(passportCode(" mn-cu-2026-0001 ")).toBe("MN-CU-2026-0001");
  expect(passportCode("mv-000001")).toBe("MV-000001");
  for (const input of [["MN-CU-2026-0001"], "MV-01", "MV-1234567890123456789", "%2e%2e/MV-1234", "MN-CU-2026-0001/foo"]) {
    expect(passportCode(input)).toBeNull();
  }
});
