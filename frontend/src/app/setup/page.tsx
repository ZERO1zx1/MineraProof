import type { Metadata } from "next";
import { BootstrapForm } from "@/components/bootstrap-form";

export const metadata: Metadata = { title: "Анхны админ" };

export default function SetupPage() {
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">ONE-TIME SETUP</span>
        <h1>Анхны аюулгүй байдлын админ</h1>
        <p>
          Зөвхөн цоо шинэ, хоосон production database дээр нэг удаа ажиллана.
        </p>
      </header>
      <BootstrapForm />
    </div>
  );
}
