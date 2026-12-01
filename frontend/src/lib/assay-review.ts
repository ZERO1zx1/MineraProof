export type AssayBox = [number, number, number, number];

export type AssayField = {
  key: string;
  label: string;
  value: string | null;
  unit: string | null;
  page_number: number;
  box_2d: AssayBox | null;
  status: "OK" | "AMBER_WARNING" | "USER_CONFIRMED";
  warning_reason: string | null;
};

export function readAssayBox(value: unknown): AssayBox | null {
  if (
    !Array.isArray(value) ||
    value.length !== 4 ||
    !value.every((coordinate) => Number.isFinite(coordinate) && coordinate >= 0 && coordinate <= 1000)
  ) return null;
  const [top, left, bottom, right] = value as AssayBox;
  return top < bottom && left < right ? [top, left, bottom, right] : null;
}

export function assayBoxStyle([top, left, bottom, right]: AssayBox) {
  return {
    top: `${top / 10}%`,
    left: `${left / 10}%`,
    width: `${(right - left) / 10}%`,
    height: `${(bottom - top) / 10}%`,
  };
}

export function readAssayDraft(value: unknown) {
  if (!value || typeof value !== "object") return null;
  const draft = value as Record<string, unknown>;
  if (
    typeof draft.draft_id !== "string" ||
    typeof draft.pdf_sha256 !== "string" ||
    !/^[a-f0-9]{64}$/.test(draft.pdf_sha256) ||
    !Array.isArray(draft.extracted_fields) ||
    (draft.extracted_fields.length === 0 && draft.manual !== true) ||
    draft.extracted_fields.length > 500
  ) return null;
  const fields: AssayField[] = [];
  for (const field of draft.extracted_fields) {
    if (
      !field || typeof field !== "object" ||
      typeof field.key !== "string" || typeof field.label !== "string" ||
      !Number.isInteger(field.page_number) || field.page_number < 1 ||
      (field.value !== null && typeof field.value !== "string") ||
      (field.unit !== null && typeof field.unit !== "string")
    ) return null;
    fields.push({
      key: field.key,
      label: field.label,
      value: field.value,
      unit: field.unit,
      page_number: field.page_number,
      box_2d: readAssayBox(field.box_2d),
      status: field.status === "AMBER_WARNING" ? "AMBER_WARNING" : "OK",
      warning_reason: typeof field.warning_reason === "string" ? field.warning_reason : null,
    });
  }
  if (draft.manual === true && fields.length) return null;
  {
    const names = [
      ["sample_id", "Дээжийн дугаар", null],
      ["report_id", "Тайлангийн дугаар", null],
      ["supersedes_report_id", "Орлуулсан өмнөх тайлангийн дугаар (байвал)", null],
      ["cu_grade_pct", "Зэсийн агууламж", "%"],
      ["moisture_pct", "Чийглэг (байвал)", "%"],
    ] as const;
    for (const [key, label, unit] of names) if (!fields.some((field) => field.key === key)) fields.push({
      key, label, value: null, unit, page_number: 1, box_2d: null,
      status: "OK", warning_reason: null,
    });
  }
  return { id: draft.draft_id, pdfHash: draft.pdf_sha256, fields, manual: draft.manual === true };
}

export function editAssayField(field: AssayField, name: "value" | "unit", text: string): AssayField {
  const next = text === "" ? null : text;
  if (field[name] === next) return field;
  return { ...field, [name]: next, status: "USER_CONFIRMED", box_2d: null, warning_reason: null };
}

export function approvedAssay(fields: AssayField[]) {
  return {
    extracted_fields: fields.map((field) => ({ ...field, status: "USER_CONFIRMED" as const })),
    box_2d: fields.flatMap(({ key, page_number, box_2d }) =>
      box_2d ? [{ key, page_number, box_2d }] : [],
    ),
  };
}

export function manualAssayReady(fields: AssayField[]) {
  const items = new Map(fields.map((field) => [field.key, field.value?.trim() ?? ""]));
  const sample = items.get("sample_id") ?? "";
  const report = items.get("report_id") ?? "";
  const prior = items.get("supersedes_report_id") ?? "";
  const grade = items.get("cu_grade_pct") ?? "";
  const moisture = items.get("moisture_pct") ?? "";
  const validId = (value: string) => /^[A-Z0-9][A-Z0-9._/-]{0,79}$/i.test(value);
  const validPercent = (value: string) =>
    /^(?:0|[1-9][0-9]?|100)(?:\.[0-9]{1,4})?$/.test(value) && Number(value) <= 100;
  return validId(sample) && validId(report) && (!prior || validId(prior)) &&
    report.toUpperCase() !== prior.toUpperCase() && validPercent(grade) &&
    (!moisture || validPercent(moisture));
}
