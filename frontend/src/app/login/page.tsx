import type { Metadata } from "next";
import Link from "next/link";
import { LoginForm } from "@/components/login-form";

export const metadata: Metadata = { title: "Нэвтрэх" };

export default function LoginPage() {
  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">6-ROLE ACCESS</span>
        <h1>Нэвтрэх</h1>
        <p>
          Gmail / +976 утас + Argon2id password, 5 минутын OTP, эсвэл Mobile
          approval ашиглана.
        </p>
        <Link className="text-button" href="/key-setup">
          Шинэ төхөөрөмжийн signing key бэлдэх →
        </Link>
      </header>
      <LoginForm />
    </div>
  );
}
