export type PdfRecord = {
  revision: number;
  sha256: string;
  state: "VERIFIED" | "SUPERSEDED" | "VOID" | "NOT_CURRENT";
};

export type PdfRegistry = { lotCode: string; items: PdfRecord[]; truncated: boolean };

export function classifyPdf(hash: string, registry: PdfRegistry) {
  const matched = registry.items.find((item) => item.sha256 === hash);
  if (matched) return { state: matched.state, revision: matched.revision };
  if (!registry.items.length || registry.truncated) return { state: "UNKNOWN" } as const;
  return { state: "TAMPERED" } as const;
}
