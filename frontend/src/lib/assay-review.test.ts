import { expect, test } from "vitest";
import { approvedAssay, assayBoxStyle, editAssayField, readAssayBox, readAssayDraft } from "./assay-review";

test("draws Gemini y/x boxes in the matching area of the PDF page", () => {
  const box = readAssayBox([135, 250, 210, 520]);
  expect(box && assayBoxStyle(box)).toEqual({ top: "13.5%", left: "25%", height: "7.5%", width: "27%" });
  expect(readAssayBox([200, 10, 100, 500])).toBeNull();
  expect(readAssayBox([0, 0, 0, 10])).toBeNull();
  expect(readAssayBox([0, 0, 80, 1001])).toBeNull();
  expect(readAssayBox(["0", 0, 80, 100])).toBeNull();
});

test("removes only the edited field's citation from the signed payload", () => {
  const original = { key: "copper", label: "Copper", value: "<0.01", unit: "%", page_number: 2, box_2d: [12, 20, 100, 110], status: "AMBER_WARNING", warning_reason: "Check detection limit" };
  const draft = readAssayDraft({
    draft_id: "draft",
    pdf_sha256: "0".repeat(64),
    extracted_fields: [original, { ...original, key: "silver", page_number: 1, status: "USER_CONFIRMED" }],
  })!;
  expect(draft.fields[1].status).toBe("OK");
  const edited = editAssayField(draft.fields[0], "value", "0.02");
  expect(edited).toMatchObject({ value: "0.02", status: "USER_CONFIRMED", box_2d: null, warning_reason: null });
  const approved = approvedAssay([edited, draft.fields[1]]);
  expect(approved.extracted_fields.map((field) => field.status)).toEqual(["USER_CONFIRMED", "USER_CONFIRMED"]);
  expect(approved.box_2d).toEqual([{ key: "silver", page_number: 1, box_2d: original.box_2d }]);
});
