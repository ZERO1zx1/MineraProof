import type { Metadata } from "next";
import Link from "next/link";
import { SignerSetup } from "@/components/signer-setup";

export const metadata: Metadata = { title: "Төхөөрөмжийн түлхүүр" };

export default function KeySetupPage() {
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">PRODUCTION ONBOARDING</span>
        <h1>Төхөөрөмжийн гарын үсгийн түлхүүр</h1>
        <p>
          Энэ public key-г админд өгч хэрэглэгчийн бүртгэлтэй холбоно. Private
          key төхөөрөмжөөс гарахгүй.
        </p>
      </header>
      <SignerSetup />
      <div style={{ marginTop: 24 }}>
        <Link className="button primary" href="/login">
          Нэвтрэх
        </Link>
      </div>
    </div>
  );
}
