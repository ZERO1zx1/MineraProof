import { useEffect, useState } from "react";
import { apiFetch } from "../lib/api";
import type { ActiveSession } from "../lib/types";

const fallback: ActiveSession[] = [
  { id: "s1", clientType: "DESKTOP", deviceLabel: "Arch Linux · Mine HQ", createdAt: "2026-12-01 09:00", current: true },
  { id: "s2", clientType: "MOBILE", deviceLabel: "Android 3D Passport · Pixel", createdAt: "2026-11-30 18:22" },
  { id: "s3", clientType: "WEB", deviceLabel: "Weighbridge PC · Chrome", createdAt: "2026-11-30 07:45" },
];

export default function ActiveSessionsList({ token }: { token?: string }) {
  const [sessions, setSessions] = useState<ActiveSession[]>(fallback);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    if (!token) return;
    (async () => {
      try {
        const res = await apiFetch<{ sessions?: ActiveSession[] } | ActiveSession[]>("/api/v1/sessions", { token });
        if (res.ok && res.data) {
          const list = Array.isArray(res.data) ? res.data : res.data.sessions || [];
          if (list.length) setSessions(list);
        }
      } catch { /* keep fallback */ }
    })();
  }, [token]);

  async function revoke(id: string) {
    setBusy(id);
    try {
      if (token) await apiFetch(`/api/v1/sessions/${id}`, { method: "DELETE", token });
      setSessions((prev) => prev.filter((s) => s.id !== id));
    } finally { setBusy(null); }
  }

  return (
    <div className="panel">
      <div className="panel-head">
        <span className="panel-title">Active Sessions & Devices</span>
        <span className="muted" style={{ fontSize: 12 }}>GET/DELETE /api/v1/sessions</span>
      </div>
      <table className="table">
        <thead><tr><th>Device</th><th>Type</th><th>Created</th><th>Status</th><th></th></tr></thead>
        <tbody>
          {sessions.map((s) => (
            <tr key={s.id}>
              <td>{s.deviceLabel}{s.current ? <span className="badge green" style={{ marginLeft: 8 }}>Current</span> : null}</td>
              <td><span className="badge gray">{s.clientType}</span></td>
              <td className="muted mono">{s.createdAt}</td>
              <td><span className="badge green">ACTIVE</span></td>
              <td style={{ textAlign: "right" }}>
                {!s.current && <button className="btn danger" disabled={busy === s.id} onClick={() => revoke(s.id)}>{busy === s.id ? "..." : "Revoke"}</button>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
