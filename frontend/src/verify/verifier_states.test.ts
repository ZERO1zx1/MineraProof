import { describe, expect, it } from 'vitest';
import { changeOneByte, isPdf, PdfValidationError, readPdf } from './pdf_guard';
import { makeSamplePdf, pdfSamples } from './samples';
import { sha256Fallback } from './sha256';
import { canApproveExport, effectivePdfStatus, pdfVerdictSchema } from './verdict';

describe('PDF inspection and export guard', () => {
  it('checks sample structure and rejects a missing header or data after the EOF marker', async () => {
    expect(pdfSamples.every((sample) => isPdf(makeSamplePdf(sample)))).toBe(true);
    await expect(readPdf(new Blob(['text\n%%EOF\n']))).rejects.toThrow(PdfValidationError);
    await expect(readPdf(new Blob(['%PDF-1.4\n%%EOF\nextra']))).rejects.toThrow(PdfValidationError);
    const sample = makeSamplePdf(pdfSamples[0]);
    await expect(readPdf(new Blob([sample]))).resolves.toEqual(sample);
  });

  it('changes exactly one byte in a copy and rejects the modified digest for export', () => {
    const original = makeSamplePdf(pdfSamples[0]);
    const { bytes, offset } = changeOneByte(original);
    expect(bytes.length).toBe(original.length);
    expect(bytes.filter((byte, index) => byte !== original[index])).toEqual(new Uint8Array([bytes[offset]]));
    expect(isPdf(bytes)).toBe(true);

    const originalHash = sha256Fallback(original);
    const changedHash = sha256Fallback(bytes);
    expect(originalHash).toMatch(/^[a-f0-9]{64}$/);
    expect(changedHash).toMatch(/^[a-f0-9]{64}$/);
    expect(changedHash).not.toBe(originalHash);
    expect(effectivePdfStatus('VERIFIED', originalHash, originalHash)).toBe('VERIFIED');
    const changedStatus = effectivePdfStatus('VERIFIED', originalHash, changedHash);
    expect(changedStatus).toBe('TAMPERED');
    expect(canApproveExport(changedStatus!)).toBe(false);
  });

  it('keeps a matching voided PDF locked and preserves the superseded verdict', () => {
    const digest = sha256Fallback(makeSamplePdf(pdfSamples[2]));
    const verdict = pdfVerdictSchema.parse({ status: 'VOIDED', pdfSha256: digest });
    expect(effectivePdfStatus(verdict.status, digest, digest)).toBe('VOIDED');
    expect(canApproveExport(verdict.status)).toBe(false);
    expect(effectivePdfStatus('SUPERSEDED', digest, digest)).toBe('SUPERSEDED');
    expect(canApproveExport('VERIFIED')).toBe(true);
    expect(effectivePdfStatus(undefined, digest, digest)).toBeUndefined();
    expect(pdfVerdictSchema.safeParse({ status: 'VERIFIED', pdfSha256: 'bad-digest' }).success).toBe(false);
    expect(pdfVerdictSchema.parse({
      status: 'TAMPERED', pdfSha256: digest, lotCode: null, revNo: null,
    }).lotCode).toBeNull();
  });
});
