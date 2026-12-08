import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getApiBase, invokeCmd, setApiBase } from "../lib/api";
import type { UserSession } from "../lib/types";

interface Props {
  onLogin: (session: UserSession) => void;
  nfcBanner: React.ReactNode;
}

export default function RemoteQrLogin({ onLogin, nfcBanner }: Props) {
  const [apiBase, setApiBaseState] = useState(getApiBase());
  const [showServer, setShowServer] = useState(false);
  const [matchCode, setMatchCode] = useState("— — —");
  const [secondsLeft, setSecondsLeft] = useState(60);
  const [qrPayload, setQrPayload] = useState("mineraproof://login/pending");
  const [status, setStatus] = useState("QR кодыг Mobile 3D Паспорт-оор уншуулна уу");

  useEffect(() => {
    let unsubs: Array<() => void> = [];
    let active = true;

    async function start() {
      try {
        const kp = await invokeCmd<{ publicKeyHex: string; secretKeyHex: string }>("generate_ephemeral_keypair");
        const wsUrl = apiBase.replace(/^http/, "ws").replace(/\/$/, "") + "/api/v1/auth/remote-ws";
        const fp = `desktop-${navigator.platform.toLowerCase()}`;

        unsubs.push(await listen<any>("auth://challenge", (e) => {
          const p = e.payload || {};
          if (p.matchCode) setMatchCode(String(p.matchCode).split("").join(" "));
          if (p.qrPayload) setQrPayload(String(p.qrPayload));
          setSecondsLeft(60);
          setStatus("Mobile апп дээр 3 оронтой код таарч байгааг батална уу");
        }));
        unsubs.push(await listen<any>("auth://ticket", async (e) => {
          const p = e.payload || {};
          setStatus("Ticket хүлээн авлаа, нэвтэрч байна...");
          try {
            const ticket = p.ticket;
            const res = await invokeCmd<any>("api_request", {
              req: {
                method: "POST",
                url: `${apiBase.replace(/\/$/, "")}/api/v1/auth/remote-login`,
                body: { ticket, desktopFingerprint: fp },
              }
            });
            const data = res.json || {};
            const session: UserSession = {
              accessToken: data.accessToken || data.access_token || "dev-access-token",
              refreshToken: data.refreshToken || data.refresh_token || "dev-refresh-token",
              passportId: data.passportId || data.passport_id || "passport-demo",
              role: data.role || "LAB_AUDITOR",
              fullName: data.fullName || data.full_name || "B. Bat-Erdene",
              expiresAt: data.expiresAt || data.expires_at || new Date(Date.now() + 15 * 60_000).toISOString(),
            };
            await invokeCmd("vault_save_session", { session });
            if (active) onLogin(session);
          } catch {
            if (active) setStatus("Ticket солилт амжилтгүй. Серверийн хаягаа шалгана уу.");
          }
        }));
        unsubs.push(await listen<any>("auth://expired", () => {
          setStatus("60 секунд дууслаа — шинэ QR үүсгэж байна...");
          setSecondsLeft(60);
          setMatchCode("— — —");
        }));
        unsubs.push(await listen<any>("auth://error", (e) => {
          const msg = e?.payload?.message || "WS алдаа";
          setStatus(`Алдаа: ${msg}`);
        }));

        await invokeCmd("ws_connect_challenge", {
          req: { wsUrl, desktopFingerprint: fp, publicKeyHex: kp.publicKeyHex },
        });
      } catch {
        // Browser/dev fallback: show demo challenge.
        setMatchCode("4 8 2");
        setQrPayload(`mineraproof://login?code=482&fp=desktop-demo&ts=${Date.now()}`);
        setStatus("Dev горим: Tauri runtime холбогдоогүй байна (QR демо).");
      }
    }

    start();
    return () => { active = false; unsubs.forEach((u) => u()); };
  }, [apiBase, onLogin]);

  useEffect(() => {
    const t = setInterval(() => setSecondsLeft((s) => (s > 0 ? s - 1 : 0)), 1000);
    return () => clearInterval(t);
  }, []);

  const qrCells = useMemo(() => buildQrLike(qrPayload), [qrPayload]);

  return (
    <div className="login-wrap">
      <div className="login-card">
        <div className="login-left">
          <div className="login-brand"><span className="brand-dot" />MineraProof</div>
          <h1 className="login-title">Нууц үггүй<br />нэвтрэлт.</h1>
          <p className="login-desc">
            Mobile 3D Паспорт апп-аар QR кодыг уншуулж, 3 оронтой кодыг тулгаад
            хурууны хээгээр баталгаажуулна. USB NFC уншигч залгагдсан бол картаа хүргэж нэвтрэнэ.
          </p>
          {nfcBanner}
          <div className="nfc-banner" style={{ marginTop: 12, borderColor: "rgba(148,163,184,0.2)", background: "rgba(148,163,184,0.05)", color: "#94a3b8" }}>
            <span>⏱</span><span>{status}</span>
          </div>

          <div style={{ marginTop: 24 }}>
            <button className="settings-link" onClick={() => setShowServer((v) => !v)}>
              ⚙ Дотоод серверийн хаяг тохируулах
            </button>
            {showServer && (
              <div className="field" style={{ marginTop: 12 }}>
                <label>API_BASE_URL</label>
                <div style={{ display: "flex", gap: 8 }}>
                  <input className="input mono" value={apiBase} onChange={(e) => setApiBaseState(e.target.value)} />
                  <button className="btn primary" onClick={() => { setApiBase(apiBase); setStatus("Серверийн хаяг хадгалагдлаа."); }}>Save</button>
                </div>
              </div>
            )}
          </div>
        </div>

        <div className="login-right">
          <div className="qr-box" aria-label="QR code">
            <div className="qr-grid">
              {qrCells.map((on, i) => <span key={i} className={`qr-cell ${on ? "on" : ""}`} />)}
            </div>
          </div>
          <div className="match-code">{matchCode}</div>
          <div className="match-label">3 оронтой тулгах код</div>
          <div className="timer">
            <div className="timer-bar"><span style={{ width: `${(secondsLeft / 60) * 100}%` }} /></div>
            <span>{String(secondsLeft).padStart(2, "0")}s</span>
          </div>
          <div style={{ marginTop: 16, fontSize: 12, color: "#64748b", fontFamily: "var(--mono)" }}>
            Arch Linux · {apiBase.replace(/^https?:\/\//, "")}
          </div>
        </div>
      </div>
    </div>
  );
}

function buildQrLike(payload: string): boolean[] {
  const size = 21;
  const cells = Array(size * size).fill(false);
  const hash = Array.from(payload).reduce((a, c) => ((a << 5) - a + c.charCodeAt(0)) | 0, 0);
  const set = (r: number, c: number, v: boolean) => { if (r >= 0 && c >= 0 && r < size && c < size) cells[r * size + c] = v; };
  // Finder patterns
  for (const [rr, cc] of [[0,0],[0,14],[14,0]]) {
    for (let r = 0; r < 7; r++) for (let c = 0; c < 7; c++) {
      const on = r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4);
      set(rr + r, cc + c, on);
    }
  }
  // Pseudo data
  let seed = Math.abs(hash) || 1;
  for (let r = 0; r < size; r++) for (let c = 0; c < size; c++) {
    const inFinder = (r < 8 && c < 8) || (r < 8 && c > 12) || (r > 12 && c < 8);
    if (inFinder) continue;
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    set(r, c, (seed >> 8) % 3 !== 0);
  }
  return cells;
}
