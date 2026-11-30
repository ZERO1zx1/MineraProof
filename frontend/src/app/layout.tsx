import type { Metadata, Viewport } from "next";
import Link from "next/link";
import "./globals.css";
import "maplibre-gl/dist/maplibre-gl.css";

export const metadata: Metadata = {
  title: {
    default: "MineraProof — Эрдэс ба нүүрстөрөгчийн паспорт",
    template: "%s · MineraProof",
  },
  description:
    "Offline-first critical minerals and carbon passport for Mongolia.",
  openGraph: {
    title: "MineraProof",
    description: "Cryptographic proof from mine to border.",
    type: "website",
  },
};

export const viewport: Viewport = {
  colorScheme: "dark",
  themeColor: "#0b0f17",
};

export default function RootLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="mn">
      <body>
        <a className="skip-link" href="#main">
          Үндсэн хэсэг рүү очих
        </a>
        <header className="topbar">
          <Link className="brand" href="/" aria-label="MineraProof home">
            <span className="brand-mark" aria-hidden="true">
              M
            </span>
            <span>MineraProof</span>
            <small>v1.0</small>
          </Link>
          <nav aria-label="Primary">
            <Link href="/#solution">Шийдэл</Link>
            <Link href="/#workflow">6 дүр</Link>
            <Link href="/#security">Аюулгүй байдал</Link>
            <Link href="/verify">PDF шалгах</Link>
          </nav>
          <div className="top-actions">
            <Link className="button secondary compact" href="/login">
              Нэвтрэх
            </Link>
            <Link className="button primary compact" href="/#lookup">
              Паспорт шалгах
            </Link>
          </div>
        </header>
        <main id="main">{children}</main>
        <footer>
          <div>
            <strong>MineraProof</strong>
            <p>Уурхайгаас хил хүртэлх баталгааны хэлхээ.</p>
          </div>
          <div>
            <span className="eyebrow">Standards</span>
            <p>RFC 8785 · Ed25519 · GS1 EPCIS 2.0 · RMI EMRT 2.11</p>
          </div>
          <div>
            <span className="eyebrow">Operations</span>
            <p>
              <Link href="/key-setup">Device key</Link> ·{" "}
              <Link href="/login">Secure login</Link> ·{" "}
              <Link href="/verify">PDF verify</Link>
            </p>
          </div>
        </footer>
      </body>
    </html>
  );
}
