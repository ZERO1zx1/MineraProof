export type ExportReview = {
  effective_revision: number;
  revision_sha256: string;
  assay_sha256: string;
  status: "DISPUTED" | "ANCHORED_EFFECTIVE";
};

export function exportReview(value: unknown): ExportReview | null {
  if (!value || typeof value !== "object") return null;
  const review = value as Partial<ExportReview>;
  const digest = (value: unknown) => typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
  if ((review.status !== "DISPUTED" && review.status !== "ANCHORED_EFFECTIVE") ||
      !Number.isInteger(review.effective_revision) || Number(review.effective_revision) < 0 ||
      !digest(review.revision_sha256) || !digest(review.assay_sha256)) return null;
  return review as ExportReview;
}

export function canDecideExport(review: ExportReview, decision: string) {
  return decision === "BLOCK" || (review.status === "ANCHORED_EFFECTIVE" && (decision === "HOLD" || decision === "APPROVE"));
}
