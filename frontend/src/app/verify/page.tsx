import type { Metadata } from "next";
import { PdfVerifier } from "@/components/pdf-verifier";
export const metadata: Metadata = { title: "PDF тайлан шалгах" };

export default async function VerifyPage({
  searchParams,
}: {
  searchParams: Promise<{ lot?: string | string[] }>;
}) {
  const { lot } = await searchParams;
  const initialLot = typeof lot === "string" && /^(?:MN-[A-Z]{2}-\d{4}-\d{4}|MV-\d{4,})$/.test(lot) ? lot : "";
  return (
    <div className="page-shell">
      <header className="page-header">
        <h1>PDF тайлан шалгах</h1>
        <p>Тайлан бүртгэлтэй таарч байгаа эсэх, хүчинтэй эсвэл шинэ хувилбараар солигдсон эсэхийг шалгана.</p>
      </header>
      <PdfVerifier key={initialLot} initialLot={initialLot} />
    </div>
  );
}
