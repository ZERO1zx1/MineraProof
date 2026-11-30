import Link from "next/link";
import { LookupWidget } from "@/components/lookup-widget";
import { PrivacyToggle } from "@/components/privacy-toggle";

const metrics = [
  ["PUBLIC", "Нэвтрэхгүй паспорт шалгалт", "PII болон арилжааны үнэ задрахгүй"],
  ["6 RBAC", "Үүрэгт суурилсан эрх", "Endpoint бүр дээр сервер дахин шалгана"],
  ["OFFLINE", "Талбайн тасалдалд тэсвэртэй", "Signed outbox ба conflict queue"],
  ["EPCIS 2.0", "Машинаар уншигдах экспорт", "Audit bundle ба revision chain"],
];

const stages = [
  ["01", "MINE_OPERATOR", "Багц, MV лиценз, NFC/QR лац", "mine_sig"],
  ["02", "DRIVER", "Маршрут ба GPS checkpoint", "device_sig"],
  ["03", "ENERGY_PROVIDER", "I-REC / Scope 2 баталгаа", "energy_sig"],
  ["04", "LAB_AUDITOR", "ISO 17025 PDF + HITL", "lab_sig"],
  ["05", "CUSTOMS_BUYER", "Tamper check + Export Gate", "buyer_sig"],
];

const roles = [
  [
    "MINE_OPERATOR",
    "Web · Desktop · Android",
    "Багц үүсгэж, лац ба жинлүүрийг холбоно.",
  ],
  ["DRIVER", "Android · Web", "Зөвхөн оноогдсон ачаа; үнэ харахгүй."],
  [
    "ENERGY_PROVIDER",
    "Web · Desktop",
    "I-REC, Scope 2 нотолгоонд гарын үсэг зурна.",
  ],
  ["LAB_AUDITOR", "Web · Desktop", "PDF extraction-ийг хүн хянаж батална."],
  ["CUSTOMS_BUYER", "Web · Android", "Export Gate ба compliance dossier."],
  [
    "SECURITY_ADMIN",
    "Web · Desktop",
    "DID түлхүүр, audit chain, sync conflict.",
  ],
];

const security = [
  [
    "01",
    "Zero-secret clients",
    "API/KMS түлхүүрүүд зөвхөн server .env дээр байрлана.",
  ],
  [
    "02",
    "Strict cross-language crypto",
    "RFC 8785 JCS + Ed25519 strict verification.",
  ],
  [
    "03",
    "Envelope encryption",
    "Revision бүр шинэ AES-256-GCM DEK; chain дээр SHA-256.",
  ],
  [
    "04",
    "Append-only audit",
    "DB trigger + advisory transaction lock + hash chain.",
  ],
  [
    "05",
    "1-byte PDF defense",
    "Local WebCrypto hash + EOF/ByteRange shadow check.",
  ],
  [
    "06",
    "Regulatory ready",
    "EPCIS 2.0 · EMRT 2.11 · EU Battery Passport · IFRS S2.",
  ],
];

export default function HomePage() {
  return (
    <>
      <section className="hero section-shell">
        <div className="hero-copy">
          <span className="eyebrow">MONGOLIA · OFFLINE-FIRST · RWA</span>
          <h1>
            Эрдэс ба нүүрстөрөгчийн <em>криптограф паспорт</em>
          </h1>
          <p>
            Уурхайгаас хил хүртэлх багц бүрийг пассив NFC, Ed25519 QR, гэрээний
            milestone, ISO 17025 болон I-REC баталгаагаар нэг хэлхээнд холбоно.
          </p>
          <div className="hero-chips">
            <span>0 Mbps verify</span>
            <span>&lt;200B QR</span>
            <span>6-role RBAC</span>
          </div>
        </div>
        <LookupWidget />
      </section>

      <section
        className="metric-strip section-shell"
        aria-label="Production capabilities"
      >
        {metrics.map(([value, label, source]) => (
          <article key={value}>
            <strong>{value}</strong>
            <h2>{label}</h2>
            <p>{source}</p>
          </article>
        ))}
      </section>

      <section className="section-shell section-block" id="solution">
        <div className="section-heading">
          <span className="eyebrow">01 · CHAIN OF CUSTODY</span>
          <h2>Нэг паспорт. Таван баталгаажуулагч.</h2>
          <p>
            Хүн бүр зөвхөн өөрийн үүргийн хүрээнд өгөгдөл харж, дараагийн
            баталгааг нээнэ.
          </p>
        </div>
        <div className="pipeline" id="workflow">
          {stages.map(([number, role, description, sig]) => (
            <article key={role}>
              <span>{number}</span>
              <h3>{role}</h3>
              <p>{description}</p>
              <code>{sig}</code>
            </article>
          ))}
        </div>
        <PrivacyToggle />
      </section>

      <section className="section-shell section-block alt">
        <div className="section-heading">
          <span className="eyebrow">02 · ROLE ECOSYSTEM</span>
          <h2>6 дүр. Яг таг эрх.</h2>
        </div>
        <div className="role-grid">
          {roles.map(([role, clients, copy]) => (
            <article key={role}>
              <div>
                <span className="role-dot" />
                {role}
              </div>
              <code>{clients}</code>
              <p>{copy}</p>
            </article>
          ))}
          <article className="public-role">
            <div>
              <span className="role-dot public" />
              PUBLIC · ZERO LOGIN
            </div>
            <code>Any browser / phone</code>
            <p>
              LOT-ID, MV лиценз, effective revision, I-REC, milestone явц.
              Жолоочийн PII болон үнэ огт байхгүй.
            </p>
          </article>
        </div>
      </section>

      <section className="section-shell section-block" id="security">
        <div className="section-heading">
          <span className="eyebrow">03 · PROOF, NOT PROMISES</span>
          <h2>Хамгаалалт бүр шалгагддаг.</h2>
        </div>
        <div className="proof-grid">
          {security.map(([n, title, copy]) => (
            <article key={n}>
              <span>{n}</span>
              <h3>{title}</h3>
              <p>{copy}</p>
            </article>
          ))}
        </div>
      </section>

      <section className="architecture-band section-shell">
        <div className="section-heading">
          <span className="eyebrow">ONE API_BASE_URL</span>
          <h2>Нэг backend. Гурван клиент.</h2>
        </div>
        <div className="client-grid">
          <article>
            <span>WEB</span>
            <h3>Next.js</h3>
            <p>Public verify · Buyer · Lab · Admin</p>
          </article>
          <article>
            <span>DESKTOP</span>
            <h3>Tauri v2</h3>
            <p>Stronghold · SQLite · Weighbridge</p>
          </article>
          <article>
            <span>FIELD</span>
            <h3>Flutter Android</h3>
            <p>Keystore · NFC/QR · Offline GPS</p>
          </article>
        </div>
      </section>

      <section className="final-cta section-shell">
        <div>
          <span className="eyebrow">PRODUCTION ACCESS</span>
          <h2>Паспорт шалгах эсвэл системд нэвтрэх.</h2>
        </div>
        <div>
          <Link className="button primary" href="/login">
            Системд нэвтрэх
          </Link>
          <Link className="button secondary" href="/verify">
            PDF шалгах
          </Link>
        </div>
      </section>
    </>
  );
}
