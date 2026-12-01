"use client";

import { useEffect, useState } from "react";
import {
  ensureBrowserSigner,
  type BrowserSignerInfo,
} from "@/lib/browser-signer";

export function SignerSetup({ compact = false }: { compact?: boolean }) {
  const [info, setInfo] = useState<BrowserSignerInfo | null>(null);
  const [error, setError] = useState(false);
  const [copyNotice, setCopyNotice] = useState("");
  useEffect(() => {
    let active = true;
    ensureBrowserSigner()
      .then((key) => { if (active) setInfo(key); })
      .catch(() => { if (active) setError(true); });
    return () => { active = false; };
  }, []);
  return (
    <section className={compact ? "data-card form-stack" : "panel form-stack"}>
      <span className="eyebrow">ГАРЫН ҮСЭГ</span>
      <strong role="status">
        {error ? "Төхөөрөмжийн түлхүүрийг нээж чадсангүй" : info ? "Төхөөрөмжийн түлхүүр бэлэн" : "Төхөөрөмжийн түлхүүрийг шалгаж байна…"}
      </strong>
      <p className="muted">
        Нууц түлхүүр энэ хөтөчөөс гарахгүй. Үйлдэл батлахын тулд ил түлхүүрээ админаар бүртгүүлнэ. Өөр хэрэглэгчээр нэвтрэхдээ тусдаа хөтчийн профайл ашиглаарай.
      </p>
      {info && (
        <>
          <div className="field">
            <label htmlFor="device-pubkey">Ил түлхүүр</label>
            <input
              id="device-pubkey"
              className="mono"
              readOnly
              value={info.publicKey}
            />
          </div>
          <div className="inline-actions">
            <button
              type="button"
              className="button secondary"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(info.publicKey);
                  setCopyNotice("Ил түлхүүрийг хууллаа.");
                } catch {
                  setCopyNotice("Автоматаар хуулж чадсангүй. Талбар дээрх ил түлхүүрийг гараар хуулна уу.");
                }
              }}
            >
              Ил түлхүүр хуулах
            </button>
            <code>{info.deviceId}</code>
          </div>
          {copyNotice && <p role="status">{copyNotice}</p>}
        </>
      )}
      {error && <p className="banner warning" role="alert">HTTPS холболттой, Ed25519 дэмждэг хөтчөөр нээнэ үү. Түлхүүрийг сэргээх шаардлагатай бол админд хандана уу.</p>}
    </section>
  );
}
