import Link from "next/link";
import { connection } from "next/server";
import { LookupWidget } from "@/components/lookup-widget";
import { stageDemoEnabled } from "@/lib/stage-demo";

const steps = [
  ["01", "Багцаа олох", "Ачилтын код эсвэл зөвшөөрлийн дугаараар паспортоо нээнэ."],
  ["02", "PDF-ээ шалгах", "Файл танай төхөөрөмж дээр үлдэнэ. Веб зөвхөн ачилтын бүртгэлийг татна."],
  ["03", "Хариуг унших", "Файл таарсан, солигдсон, таараагүй эсвэл хүчингүй болсныг ялгаж харна."],
];

export default async function HomePage() {
  await connection();
  const demo = stageDemoEnabled();
  return (
    <>
      <section className="hero section-shell" aria-labelledby="site-heading">
        <div className="hero-copy">
          <span className="eyebrow">MINERAPROOF / АЧИЛТЫН ПАСПОРТ</span>
          <h1 id="site-heading">Зөв ачилт.<br /><em>Зөв тайлан.</em></h1>
          <p>Зэсийн баяжмалын паспорт нээгээд, лабораторийн PDF тайлан чинь бүртгэлтэй хувилбартай таарч байгаа эсэхийг шалга.</p>
          <div className="hero-actions">
            {demo ? <Link className="button primary" href="/verify?lot=MN-CU-2026-0001">Жишээ PDF шалгах →</Link>
              : <Link className="button primary" href="/verify">PDF тайлан шалгах →</Link>}
            {demo && <Link className="button secondary" href="/passport/MN-CU-2026-0001">Жишээ паспорт</Link>}
          </div>
          {demo && <p className="demo-note">Туршилтын орчин · Зөвхөн зохиомол өгөгдөл</p>}
        </div>
        <LookupWidget />
      </section>
      <section className="section-shell section-block" id="solution">
        <div className="section-heading">
          <span className="eyebrow">ПАСПОРТ ШАЛГАХ</span>
          <h2>Гурван алхам.</h2>
        </div>
        <div className="proof-grid website-steps">
          {steps.map(([number, title, copy]) => (
            <article key={number}>
              <span>{number}</span><h3>{title}</h3><p>{copy}</p>
            </article>
          ))}
        </div>
      </section>
      <section className="section-shell section-block alt" id="security">
        <div className="section-heading">
          <span className="eyebrow">ЮУГ НОТЛОХ ВЭ?</span>
          <h2>Ижил файл уу? Хүчинтэй хувилбар уу?</h2>
          <p>Файлын хэш нь хурууны хээ шиг. Файлын байт бүртгэлтэй таарч байгааг шалгана. Энэ нь лабораторийн хэмжилт үнэн эсвэл дээж солигдоогүйг дангаараа батлахгүй. Жолоочийн хувийн мэдээлэл, арилжааны үнэ нийтийн паспортад харагдахгүй.</p>
        </div>
        {!demo && <Link className="button secondary" href="/login">Ажлын хэсэгт нэвтрэх</Link>}
      </section>
    </>
  );
}
