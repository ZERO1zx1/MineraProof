import type { Metadata } from "next";
import { passportCode } from "@/lib/passport-code";
import { ApiError, apiFetch } from "@/lib/api-client";
import type { PublicPassportDto } from "@/types/passport";
import { PassportOfflinePreparation } from "@/components/passport-offline-preparation";
import { PublicFreshness } from "@/components/public-freshness";
import { PublicNavigation } from "@/components/public-navigation";
import { passportStateLabel } from "@/lib/passport-state";
import { ConcessionMap } from "@/components/concession-map";

export const metadata: Metadata = { title: "Ачилтын паспорт" };

export default async function PassportPage({
  params,
}: {
  params: Promise<{ lotId: string }>;
}) {
  const { lotId } = await params;
  const code = passportCode(lotId);
  let passport: PublicPassportDto | null = null;
  let error: string | null = null;
  try {
    if (!code) throw new ApiError(404, "LOT_NOT_FOUND");
    passport = await apiFetch<PublicPassportDto>(
      `/api/v1/public/passport/${encodeURIComponent(code)}`,
    );
  } catch (cause) {
    error =
      cause instanceof ApiError && cause.status === 404
        ? "LOT_NOT_FOUND"
        : "API_UNAVAILABLE";
  }

  if (!passport)
    return (
      <div className="page-shell">
        <header className="page-header">
          <span className="eyebrow">НИЙТИЙН ПАСПОРТ</span>
          <h1 className="mono">{code ?? "Ачилтын паспорт"}</h1>
        </header>
        <PassportOfflinePreparation />
        <div className="banner warning">
          <strong>{error === "LOT_NOT_FOUND" ? "Ачилт олдсонгүй" : "Бүртгэлтэй холбогдсонгүй"}</strong>
          <p>{error === "LOT_NOT_FOUND" ? "Код эсвэл лицензийн дугаараа шалгана уу." : "Түр хүлээгээд дахин оролдоно уу."}</p>
        </div>
        <PublicNavigation href="/passport-app">← Дахин хайх</PublicNavigation>
      </div>
    );

  const valid = passport.status === "ANCHORED_EFFECTIVE";
  const voided = passport.status === "VOIDED";
  const revocation = passport.revocationAnchorStatus;
  const immutableVoid = revocation === "CONFIRMED" && Boolean(passport.revocationTxHash);
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">НИЙТИЙН ПАСПОРТ</span>
        <h1 className="mono">{passport.lotCode}</h1>
        <p>Энд арилжааны үнэ болон жолоочийн хувийн мэдээллийг харуулахгүй.</p>
      </header>
      <PassportOfflinePreparation />
      {passport.isSynthetic && <p className="banner warning">Зохиомол демо өгөгдөл. Бодит лабораторийн тайлан, блокчэйний гүйлгээ биш.</p>}
      <PublicFreshness>
      <div className={`banner ${valid ? "success" : "warning"}`}>
        <strong>{valid ? "✓ Хүчинтэй" : passportStateLabel(passport.status)}</strong>
        {passport.effectiveRevision > 0 && <> · Хувилбар {passport.effectiveRevision}</>}
        {voided && revocation === "LOCAL_ONLY" && <p>Зөвхөн жишээ орчинд хүчингүй болгосон. Блокчэйнд илгээгээгүй.</p>}
        {voided && !passport.isSynthetic && revocation !== "LOCAL_ONLY" && <p>
          {immutableVoid ? "Хүчингүй болгосон тэмдэглэгээ блокчэйнд баталгаажсан."
            : revocation === "QUEUED" || revocation === "SUBMITTED" ? "Бүртгэлд хүчингүй. Блокчэйний баталгааг хүлээж байна."
            : revocation === "NEEDS_REVIEW" ? "Бүртгэлд хүчингүй. Блокчэйний баталгааг нягталж байна."
            : "Бүртгэлд хүчингүй. Блокчэйний баталгааны мэдээлэл алга."}
        </p>}
      </div>
      </PublicFreshness>
      <div className="data-grid">
        <Data label="MV лиценз" value={passport.mvLicense} />
        <Data
          label="I-REC гэрчилгээ"
          value={passport.irecCertId || "Хавсаргаагүй"}
        />
        <Data
          label="Гүйцэтгэсэн алхам"
          value={`${passport.completedMilestones} / ${passport.totalMilestones}`}
        />
        <Data
          label="Тайлангийн SHA-256"
          value={passport.labPdfSha256 || "Хавсаргаагүй"}
          mono
        />
        <Data
          label="Блокчэйний гүйлгээ"
          value={passport.anchorTxHash || (passport.isSynthetic ? "Демод гүйлгээ хийхгүй" : "Бүртгэгдээгүй")}
          mono
        />
        {voided && immutableVoid && passport.revocationTxHash && <Data label="Хүчингүй болгосон гүйлгээ" value={passport.revocationTxHash} mono />}
      </div>
      <ConcessionMap polygon={passport.concessionGeoJson} />
      <div className="passport-actions">
        <PublicNavigation href={`/verify?lot=${encodeURIComponent(passport.lotCode)}`}>Энэ ачилтын PDF шалгах</PublicNavigation>
        <PublicNavigation href="/passport-app">Өөр паспорт</PublicNavigation>
      </div>
    </div>
  );
}

function Data({
  label,
  value,
  mono = false,
}: {
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <article className="data-card">
      <span>{label}</span>
      <strong className={mono ? "mono" : undefined}>{value}</strong>
    </article>
  );
}
