const encoder = new TextEncoder();
const HEADER = encoder.encode('%PDF-');
const EOF = encoder.encode('%%EOF');
const PDF_WHITESPACE = new Set([0x09, 0x0a, 0x0c, 0x0d, 0x20]);

function endOfContents(bytes: Uint8Array): number {
  let end = bytes.length;
  while (end > 0 && PDF_WHITESPACE.has(bytes[end - 1])) end--;
  return end - EOF.length;
}

export function isPdf(bytes: Uint8Array): boolean {
  const end = endOfContents(bytes);
  return end > HEADER.length
    && HEADER.every((value, index) => bytes[index] === value)
    && EOF.every((value, index) => bytes[end + index] === value);
}

export class PdfValidationError extends Error {
  constructor() {
    super('Expected %PDF- header and a clean %%EOF marker');
    this.name = 'PdfValidationError';
  }
}

export async function readPdf(file: Blob): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (!isPdf(bytes)) throw new PdfValidationError();
  return bytes;
}

export function changeOneByte(bytes: Uint8Array): { bytes: Uint8Array<ArrayBuffer>; offset: number } {
  if (!isPdf(bytes)) throw new PdfValidationError();

  // Leave the magic header and final marker intact so the digest detects the change.
  const offset = Math.floor((HEADER.length + endOfContents(bytes)) / 2);
  const modified = bytes.slice();
  modified[offset] ^= 0x01;
  return { bytes: modified, offset };
}
