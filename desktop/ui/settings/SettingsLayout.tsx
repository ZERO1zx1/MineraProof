import { useState } from "react";
import { invokeCmd } from "../lib/api";
import HardwareAndServerPanel from "./HardwareAndServerPanel";

type Section = "general" | "server" | "hardware" | "vault" | "sqlite";

const sections: Array<{ id: Section; label: string }> = [
  { id: "general", label: "General" },
  { id: "server", label: "Local Server & TLS" },
  { id: "hardware", label: "Hardware (NFC & Serial)" },
  { id: "vault", label: "Stronghold Vault" },
  { id: "sqlite", label: "Offline SQLite" },
];

export default function SettingsLayout({ onWipe }: { onWipe: () => Promise<void> }) {
  const [section, setSection] = useState<Section>("general");
  const [lang, setLang] = useState("mn");
  const [autoLock, setAutoLock] = useState("15");
  const [busy, setBusy] = useState(false);

  async function clearOutbox() {
    setBusy(true);
    try {
      const n = await invokeCmd<number>("outbox_clear_synced");
      alert(`Cleared ${n} synced outbox rows.`);
    } catch (e) { alert(String(e)); }
    finally { setBusy(false); }
  }

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-sub">Local server, hardware, vault, and offline storage configuration. No server secrets stored in binary.</p>
        </div>
      </div>

      <div className="settings-layout">
        <div className="settings-nav">
          {sections.map((s) => (
            <button key={s.id} className={section === s.id ? "active" : ""} onClick={() => setSection(s.id)}>{s.label}</button>
          ))}
        </div>

        <div className="panel settings-section">
          {section === "general" && (
            <>
              <h3>General</h3>
              <p className="sec-desc">Language, appearance, and keyboard shortcuts.</p>
              <div className="field-row">
                <div className="field"><label>Language</label>
                  <select className="input" value={lang} onChange={(e) => setLang(e.target.value)}>
                    <option value="mn">Монгол</option><option value="en">English</option>
                  </select>
                </div>
                <div className="field"><label>Appearance</label><select className="input" defaultValue="dark"><option value="dark">Dark Slate</option></select></div>
              </div>
              <div className="divider" />
              <div className="field"><label>Keyboard shortcuts</label>
                <div className="muted" style={{ fontSize: 13, lineHeight: 1.8 }}>
                  <div><span className="kbd">Ctrl+K</span> Global search</div>
                  <div><span className="kbd">Ctrl+V</span> PDF verify</div>
                  <div><span className="kbd">Ctrl+S</span> Local save</div>
                </div>
              </div>
            </>
          )}

          {section === "server" && (
            <>
              <h3>Local Server & TLS</h3>
              <p className="sec-desc">Configure private LAN backend endpoint and TLS pinning.</p>
              <HardwareAndServerPanel />
            </>
          )}

          {section === "hardware" && (
            <>
              <h3>Hardware (NFC & Serial)</h3>
              <p className="sec-desc">USB PC/SC reader and weighbridge serial port configuration.</p>
              <HardwareAndServerPanel />
            </>
          )}

          {section === "vault" && (
            <>
              <h3>Stronghold Vault</h3>
              <p className="sec-desc">Session tokens and Ed25519 keys are stored in Stronghold. Wipe zeroizes and removes local session.</p>
              <div className="field" style={{ maxWidth: 320 }}>
                <label>Auto-lock</label>
                <select className="input" value={autoLock} onChange={(e) => setAutoLock(e.target.value)}>
                  <option value="5">5 minutes</option><option value="15">15 minutes</option><option value="30">30 minutes</option><option value="60">60 minutes</option>
                </select>
              </div>
              <div className="divider" />
              <div className="field">
                <label>Danger zone</label>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <button className="btn danger" onClick={onWipe}>Wipe Local Session</button>
                  <span className="muted" style={{ fontSize: 12 }}>Zeroizes vault and returns to login.</span>
                </div>
              </div>
            </>
          )}

          {section === "sqlite" && (
            <>
              <h3>Offline SQLite</h3>
              <p className="sec-desc">Local outbox queue and cache. Atomic operations use single sqlx transaction.</p>
              <div className="field-row">
                <div className="card card-pad"><div className="kpi-label">Outbox Queue</div><div className="kpi-value" style={{ fontSize: 24 }}>3</div><div className="kpi-meta warn">Pending sync</div></div>
                <div className="card card-pad"><div className="kpi-label">Local Cache</div><div className="kpi-value" style={{ fontSize: 24 }}>~2.4 MB</div><div className="kpi-meta">cached_lots + audit_cache</div></div>
              </div>
              <div className="divider" />
              <button className="btn" disabled={busy} onClick={clearOutbox}>{busy ? "Clearing..." : "Clear Synced Outbox Rows"}</button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
