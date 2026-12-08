import type { PdfStatus } from './verdict';

type Sample = {
  status: Exclude<PdfStatus, 'TAMPERED'>;
  label: { mn: string; en: string };
  fileName: string;
  lotCode: string;
  revNo: number;
};

export const pdfSamples: Sample[] = [
  {
    status: 'VERIFIED',
    label: { mn: 'Rev.1 · Хүчинтэй', en: 'Rev.1 · Active' },
    fileName: 'MP-DEMO-018-rev1.pdf', lotCode: 'MP-DEMO-018', revNo: 1,
  },
  {
    status: 'SUPERSEDED',
    label: { mn: 'Rev.0 · Шинэчлэгдсэн', en: 'Rev.0 · Superseded' },
    fileName: 'MP-DEMO-018-rev0.pdf', lotCode: 'MP-DEMO-018', revNo: 0,
  },
  {
    status: 'VOIDED',
    label: { mn: 'Rev.1 · Цуцалсан', en: 'Rev.1 · Voided' },
    fileName: 'MP-DEMO-024-rev1.pdf', lotCode: 'MP-DEMO-024', revNo: 1,
  },
];

export function makeSamplePdf(sample: Sample): Uint8Array<ArrayBuffer> {
  const text = `BT /F1 16 Tf 44 120 Td (MineraProof sample ${sample.lotCode} / Rev.${sample.revNo}) Tj ET\n`;
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 460 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>',
    `<< /Length ${text.length} >>\nstream\n${text}endstream`,
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
  ];
  let pdf = '%PDF-1.4\n';
  const xref = ['0000000000 65535 f \n'];
  for (const [index, object] of objects.entries()) {
    xref.push(`${String(pdf.length).padStart(10, '0')} 00000 n \n`);
    pdf += `${index + 1} 0 obj\n${object}\nendobj\n`;
  }
  const trailer = `trailer\n<< /Size ${xref.length} /Root 1 0 R >>\nstartxref\n${pdf.length}\n%%EOF\n`;
  return new TextEncoder().encode(`${pdf}xref\n0 ${xref.length}\n${xref.join('')}${trailer}`);
}
