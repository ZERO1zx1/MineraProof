import type { Metadata } from "next";
import Link from "next/link";
import { ApiError, apiFetch } from "@/lib/api-client";
import type { PublicPassportDto } from "@/types/passport";
import { ConcessionMap } from "@/components/concession-map";

export const metadata: Metadata = { title: "Public passport" };

export default async function PassportPage({
  params,
}: {
  params: Promise<{ lotId: string }>;
}) {
  const { lotId } = await params;
  const code = decodeURIComponent(lotId).toUpperCase();
  let passport: PublicPassportDto | null = null;
  let error: string | null = null;
  try {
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
          <span className="eyebrow">PUBLIC · ZERO LOGIN</span>
          <h1 className="mono">{code}</h1>
        </header>
        <div className="banner warning">
          <strong>{error}</strong>
          <p>
            Production database хоосон эсвэл API ажиллахгүй байна. Fake live
            passport харуулахгүй.
          </p>
        </div>
        <Link className="button secondary" href="/#lookup">
          ← Дахин хайх
        </Link>
      </div>
    );

  const valid = passport.status === "ANCHORED_EFFECTIVE";
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">PUBLIC · ZERO LOGIN · PII REDACTED</span>
        <h1 className="mono">{passport.lotCode}</h1>
        <p>Арилжааны үнэ болон жолоочийн хувийн мэдээлэл энэ DTO-д байхгүй.</p>
      </header>
      {passport.isSynthetic && <p className="banner warning">Синтетик демо өгөгдөл</p>}
      <div className={`banner ${valid ? "success" : "warning"}`}>
        <strong>{valid ? "✓ VERIFIED" : `⊘ ${passport.status}`}</strong> ·
        Effective revision {passport.effectiveRevision}
      </div>
      <div className="data-grid">
        <Data label="MV license" value={passport.mvLicense} />
        <Data
          label="I-REC certificate"
          value={passport.irecCertId || "Not attached"}
        />
        <Data
          label="Milestones"
          value={`${passport.completedMilestones} / ${passport.totalMilestones}`}
        />
        <Data
          label="Lab PDF SHA-256"
          value={passport.labPdfSha256 || "Not attached"}
          mono
        />
        <Data
          label="Anchor transaction"
          value={passport.anchorTxHash || "Awaiting finality"}
          mono
        />
        <Data label="Revision state" value={passport.status} />
      </div>
      <ConcessionMap polygon={passport.concessionGeoJson} />
      <div style={{ marginTop: 24, display: "flex", gap: 10 }}>
        <Link className="button secondary" href={{ pathname: "/verify", query: { lot: passport.lotCode } }}>
          Энэ ачилтын PDF шалгах
        </Link>
        <Link className="button secondary" href="/#lookup">
          Өөр паспорт
        </Link>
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
