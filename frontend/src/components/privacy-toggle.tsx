"use client";

import { useState } from "react";

export function PrivacyToggle() {
  const [authorized, setAuthorized] = useState(true);
  return (
    <div className="privacy-demo">
      <div className="segmented" role="group" aria-label="Visibility example">
        <button aria-pressed={authorized} onClick={() => setAuthorized(true)}>
          Гэрээний талууд
        </button>
        <button aria-pressed={!authorized} onClick={() => setAuthorized(false)}>
          Жолооч / Олон нийт
        </button>
      </div>
      <div className="privacy-card" aria-live="polite">
        {authorized ? (
          <>
            <span className="status verified">✓ AUTHORIZED</span>
            <h3>Арилжааны нөхцөл тайлагдсан</h3>
            <dl>
              <div>
                <dt>Үнэ</dt>
                <dd>Role-scoped AES-256-GCM</dd>
              </div>
              <div>
                <dt>Incoterms</dt>
                <dd>Authorized parties only</dd>
              </div>
            </dl>
          </>
        ) : (
          <>
            <span className="status neutral">◫ REDACTED</span>
            <h3>Нууцлал хадгалагдсан</h3>
            <dl>
              <div>
                <dt>Гүйцэтгэл</dt>
                <dd>4 / 5 milestone</dd>
              </div>
              <div>
                <dt>Крипто баталгаа</dt>
                <dd>Signature valid</dd>
              </div>
            </dl>
          </>
        )}
      </div>
    </div>
  );
}
