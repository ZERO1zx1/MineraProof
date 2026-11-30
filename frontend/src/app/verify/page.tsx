import type { Metadata } from "next";
import { PdfVerifier } from "@/components/pdf-verifier";

export const metadata: Metadata = { title: "1-byte PDF шалгагч" };

export default function VerifyPage() {
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">ZERO-UPLOAD · WEBCRYPTO</span>
        <h1>1-byte PDF tamper шалгагч</h1>
        <p>
          ISO 17025 PDF-ийн raw bytes hash-ийг registry commitment-тэй
          харьцуулна. VERIFIED, TAMPERED, VOIDED төлөвүүдийг өнгө + icon +
          label-аар ялгана.
        </p>
      </header>
      <PdfVerifier />
    </div>
  );
}
