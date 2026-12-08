import { z } from 'zod';

export const pdfVerdictSchema = z.object({
  status: z.enum(['VERIFIED', 'SUPERSEDED', 'TAMPERED', 'VOIDED']),
  pdfSha256: z.string().regex(/^[a-f0-9]{64}$/),
  lotCode: z.string().nullish(),
  revNo: z.number().int().nonnegative().nullish(),
});

export type PdfVerdict = z.infer<typeof pdfVerdictSchema>;
export type PdfStatus = PdfVerdict['status'];

export function canApproveExport(status: string): boolean {
  return status !== 'TAMPERED' && status !== 'VOIDED';
}

export function effectivePdfStatus(status: PdfStatus | undefined, original: string, current: string): PdfStatus | undefined {
  return original === current ? status : 'TAMPERED';
}
