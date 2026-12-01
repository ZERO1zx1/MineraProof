import type { Metadata } from "next";
import { PublicNavigation } from "@/components/public-navigation";
import { PassportOfflinePreparation } from "@/components/passport-offline-preparation";
import { LookupWidget } from "@/components/lookup-widget";
import { PassportInstall } from "@/components/passport-install";

export const metadata: Metadata = {
  title: "Паспорт mini app",
  manifest: "/passport-app.webmanifest",
  appleWebApp: { capable: true, title: "MineraProof", statusBarStyle: "black-translucent" },
  icons: { apple: "/passport-icons/apple-180.png" },
};

export default function PassportApp() {
  return (
    <div className="page-shell mini-passport">
      <header className="page-header">
        <span className="eyebrow">MINERAPROOF / НИЙТИЙН БҮРТГЭЛ</span>
        <h1>Ачилтын паспорт</h1>
        <p>QR уншуулах эсвэл ачилтын кодоор бүртгэлийг нээнэ. Нэвтрэх шаардлагагүй.</p>
      </header>
      <PassportOfflinePreparation />
      <LookupWidget />
      <section className="panel form-stack mini-options" aria-labelledby="pdf-option">
        <h2 id="pdf-option">PDF тайлан шалгах</h2>
        <p className="form-help">Тайлангаа сонгоно. Файл сервер рүү илгээгдэхгүй, харин хамгийн сүүлийн бүртгэлийг онлайнаар татна.</p>
        <PublicNavigation href="/verify">PDF шалгагч нээх</PublicNavigation>
      </section>
      <PassportInstall />
    </div>
  );
}
