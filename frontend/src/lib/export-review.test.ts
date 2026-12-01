import { expect, test } from "vitest";
import { canDecideExport, exportReview } from "./export-review";

const exact = { effective_revision: 2, revision_sha256: "1".repeat(64), assay_sha256: "2".repeat(64) };
test("disputed can only BLOCK an exact known report", () => {
  const review = exportReview({ ...exact, status: "DISPUTED" })!;
  expect(canDecideExport(review, "BLOCK")).toBe(true);
  expect(canDecideExport(review, "HOLD")).toBe(false);
  expect(canDecideExport(review, "APPROVE")).toBe(false);
  expect(exportReview({ ...exact, status: "DISPUTED", assay_sha256: null })).toBeNull();
  expect(exportReview({ ...exact, status: "VOIDED" })).toBeNull();
});
test("anchored reviews allow the three known decisions", () => {
  const review = exportReview({ ...exact, status: "ANCHORED_EFFECTIVE" })!;
  expect(["APPROVE", "HOLD", "BLOCK"].every((value) => canDecideExport(review, value))).toBe(true);
  expect(canDecideExport(review, "OTHER")).toBe(false);
});
