import { useMemo, useState } from "react";
import type { LotRow } from "../lib/types";

const demoLots: LotRow[] = [
  { lotCode: "LOT-2026-014", status: "ACTIVE", currHash: "8f2a9c0b4d11e7aa92f1c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f6c91d", netWmt: 24.82, truckPlate: "UB-4217", revision: 2, updatedAt: "2026-12-01 09:14" },
  { lotCode: "LOT-2026-013", status: "HOLD", currHash: "a10b77ef2c33d44e55f60718293a4b5c6d7e8f90a1b2c3d4e5f6c91d8f2a9c0b", netWmt: 18.1, truckPlate: "UB-1102", revision: 1, updatedAt: "2026-12-01 08:52" },
  { lotCode: "LOT-2026-012", status: "APPROVED", currHash: "7cc120ab9d8e7f6a5b4c3d2e1f00112233445566778899aabbccddeeff001122", netWmt: 31.4, truckPlate: "OR-9001", revision: 3, updatedAt: "2026-11-30 17:40" },
  { lotCode: "LOT-2026-011", status: "VOIDED", currHash: "deadbeef00112233445566778899aabbccddeeff00112233445566778899aabb", netWmt: 12.0, truckPlate: "DA-3321", revision: 1, updatedAt: "2026-11-30 15:05" },
];

const statusBadge: Record<LotRow["status"], string> = {
  DRAFT: "gray", ACTIVE: "blue", HOLD: "amber", APPROVED: "green", BLOCKED: "red", VOIDED: "red",
};

export default function OverviewDashboard() {
  const [selected, setSelected] = useState<LotRow>(demoLots[0]);
  const kpis = useMemo(() => ({
    active: demoLots.filter((l) => l.status === "ACTIVE").length,
    verified: 128,
    outbox: 3,
  }), []);

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Overview</h1>
          <p className="page-sub">Mining export lots, verification status, and offline outbox at a glance.</p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn">Export Report</button>
          <button className="btn primary">New Lot Revision</button>
        </div>
      </div>

      <div className="grid-3">
        <div className="card card-pad"><div className="kpi-label">Active Lots</div><div className="kpi-value">{kpis.active}</div><div className="kpi-meta good">+2 since yesterday</div></div>
        <div className="card card-pad"><div className="kpi-label">Verified PDFs</div><div className="kpi-value">{kpis.verified}</div><div className="kpi-meta">1-byte SHA-256 checks</div></div>
        <div className="card card-pad"><div className="kpi-label">Outbox Queue</div><div className="kpi-value">{kpis.outbox}</div><div className="kpi-meta warn">Pending sync on reconnect</div></div>
      </div>

      <div className="split">
        <div className="panel">
          <div className="panel-head">
            <span className="panel-title">Mineral Lots</span>
            <span className="muted" style={{ fontSize: 12 }}>Ctrl+K to search</span>
          </div>
          <table className="table">
            <thead><tr><th>Lot</th><th>Status</th><th>Net WMT</th><th>Truck</th><th>Rev</th><th>Updated</th></tr></thead>
            <tbody>
              {demoLots.map((lot) => (
                <tr key={lot.lotCode} onClick={() => setSelected(lot)} style={{ cursor: "pointer" }}>
                  <td className="mono">{lot.lotCode}</td>
                  <td><span className={`badge ${statusBadge[lot.status]}`}>{lot.status}</span></td>
                  <td className="mono">{lot.netWmt.toFixed(2)}</td>
                  <td className="mono muted">{lot.truckPlate}</td>
                  <td className="mono">Rev.{lot.revision}</td>
                  <td className="muted">{lot.updatedAt}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="panel">
          <div className="panel-head"><span className="panel-title">Detail Inspector</span><span className={`badge ${statusBadge[selected.status]}`}>{selected.status}</span></div>
          <div className="panel-body stack">
            <div className="kv">
              <dt>Lot Code</dt><dd>{selected.lotCode}</dd>
              <dt>Revision</dt><dd>Rev.{selected.revision}</dd>
              <dt>SHA-256</dt><dd>{selected.currHash}</dd>
              <dt>Net WMT</dt><dd>{selected.netWmt.toFixed(3)}</dd>
              <dt>Truck Plate</dt><dd>{selected.truckPlate}</dd>
            </div>
            <div className="divider" />
            <div className="field">
              <label>Role Actions (LAB_AUDITOR / CUSTOMS_BUYER)</label>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button className="btn primary" disabled={selected.status === "VOIDED"}>Approve</button>
                <button className="btn" disabled={selected.status === "VOIDED"}>Hold</button>
                <button className="btn danger">Void</button>
              </div>
              {selected.status === "VOIDED" && <div style={{ fontSize: 12, color: "var(--red)" }}>VOIDED lot is irreversible; APPROVE is disabled.</div>}
            </div>
            <details>
              <summary className="details-toggle">Техникийн дэлгэрэнгүй ▸</summary>
              <pre className="details-pre">{JSON.stringify(selected, null, 2)}</pre>
            </details>
          </div>
        </div>
      </div>
    </div>
  );
}
