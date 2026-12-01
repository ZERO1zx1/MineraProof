import type { Metadata } from "next";
import { PassportOfflinePreparation } from "@/components/passport-offline-preparation";
import { PdfVerifier } from "@/components/pdf-verifier";
import { passportCode } from "@/lib/passport-code";
import { stageDemoEnabled } from "@/lib/stage-demo";

export const metadata: Metadata = { title: "PDF тайлан шалгах" };

export default async function VerifyPage({
  searchParams,
}: {
  searchParams: Promise<{ lot?: string | string[] }>;
}) {
  const { lot } = await searchParams;
  const initialLot = passportCode(lot) ?? "";
  return (
    <div className="page-shell">
      <header className="page-header">
        <h1>PDF тайлан шалгах</h1>
        <p>Тайлан бүртгэлтэй таарч байгаа эсэх, хүчинтэй эсвэл шинэ хувилбараар солигдсон эсэхийг шалгана.</p>
      </header>
      <PassportOfflinePreparation />
      <PdfVerifier key={initialLot} initialLot={initialLot} allowDemo={stageDemoEnabled()} />
    </div>
  );
}
