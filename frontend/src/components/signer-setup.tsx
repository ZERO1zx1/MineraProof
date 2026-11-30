"use client";

import { useEffect, useState } from "react";
import {
  ensureBrowserSigner,
  type BrowserSignerInfo,
} from "@/lib/browser-signer";

export function SignerSetup({ compact = false }: { compact?: boolean }) {
  const [info, setInfo] = useState<BrowserSignerInfo | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    ensureBrowserSigner()
      .then(setInfo)
      .catch((cause) =>
        setError(cause instanceof Error ? cause.message : "KEY_SETUP_FAILED"),
      );
  }, []);
  return (
    <section className={compact ? "data-card form-stack" : "panel form-stack"}>
      <span className="eyebrow">DEVICE SIGNER</span>
      <strong>
        {info ? "Төхөөрөмжийн түлхүүр бэлэн" : "Ed25519 түлхүүр үүсгэж байна…"}
      </strong>
      <p className="muted">
        Private key нь browser-ийн IndexedDB дотор non-extractable CryptoKey
        хэлбэрээр хадгалагдана.
      </p>
      {info && (
        <>
          <div className="field">
            <label htmlFor="device-pubkey">Public key</label>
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
              onClick={() => navigator.clipboard.writeText(info.publicKey)}
            >
              Public key хуулах
            </button>
            <code>{info.deviceId}</code>
          </div>
        </>
      )}
      {error && <div className="banner warning">{error}</div>}
    </section>
  );
}
