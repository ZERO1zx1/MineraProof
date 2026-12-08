import type { SyncState } from "../lib/types";

const demoConflicts = [
  { id: "c1", lot: "LOT-2026-013", field: "net_wmt", local: "18.100", server: "18.250", parent: "a10b…77ef", head: "b22c…881a" },
];

export default function ConflictResolverDrawer({ onClose, syncState }: { onClose: () => void; syncState: SyncState }) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ width: "min(860px, calc(100vw - 32px))" }} onClick={(e) => e.stopPropagation()}>
        <div style={{ padding: 20, borderBottom: "1px solid var(--border)", display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <div>
            <div style={{ fontSize: 18, fontWeight: 700 }}>Sync / Conflict Resolver</div>
            <div style={{ fontSize: 13, color: "var(--text-muted)", marginTop: 4 }}>State: <span className="mono">{syncState}</span> · 409 SYNC_CONFLICT records</div>
          </div>
          <button className="btn" onClick={onClose}>Close</button>
        </div>
        <div style={{ padding: 20 }}>
          {demoConflicts.length === 0 ? <div className="empty">No conflicts. Outbox is clean.</div> : (
            <div className="stack">
              {demoConflicts.map((c) => (
                <div key={c.id} className="panel">
                  <div className="panel-head">
                    <span className="panel-title mono">{c.lot}</span>
                    <span className="badge red">409 SYNC_CONFLICT</span>
                  </div>
                  <div className="panel-body">
                    <div className="split-2" style={{ marginBottom: 16 }}>
                      <div className="card card-pad"><div className="kpi-label">Local</div><div className="mono" style={{ marginTop: 8 }}>{c.field} = {c.local}</div><div className="muted" style={{ marginTop: 8, fontSize: 12 }}>parent_hash: {c.parent}</div></div>
                      <div className="card card-pad"><div className="kpi-label">Server Head</div><div className="mono" style={{ marginTop: 8 }}>{c.field} = {c.server}</div><div className="muted" style={{ marginTop: 8, fontSize: 12 }}>curr_hash: {c.head}</div></div>
                    </div>
                    <div style={{ display: "flex", gap: 8 }}>
                      <button className="btn primary">Keep Local (new revision)</button>
                      <button className="btn">Accept Server</button>
                      <button className="btn danger">Mark Needs Review</button>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
