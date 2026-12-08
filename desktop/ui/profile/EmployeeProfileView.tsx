import type { UserSession } from "../lib/types";

export default function EmployeeProfileView({ session }: { session: UserSession | null }) {
  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Profile</h1>
          <p className="page-sub">Identity, bound hardware passport, and active device sessions.</p>
        </div>
      </div>

      <div className="grid-3">
        <div className="card card-pad">
          <div className="kpi-label">Identity</div>
          <div style={{ marginTop: 14, fontSize: 20, fontWeight: 700 }}>{session?.fullName || "B. Bat-Erdene"}</div>
          <div className="muted" style={{ marginTop: 4 }}>{session?.role || "LAB_AUDITOR"}</div>
          <div style={{ marginTop: 16, display: "flex", gap: 8, alignItems: "center" }}>
            <span className="mono muted">#MP-2026-014</span>
            <span className="badge green">Active Contract</span>
          </div>
        </div>
        <div className="card card-pad">
          <div className="kpi-label">Bound Hardware Passport</div>
          <div style={{ marginTop: 14, fontFamily: "var(--mono)", fontSize: 14 }}>NTAG 424 DNA</div>
          <div className="mono muted" style={{ marginTop: 8, fontSize: 12 }}>UID: 04:A1:B2:C3:D4:E5:F6</div>
          <div style={{ marginTop: 12 }}><span className="badge blue">Monotonic Counter OK</span></div>
        </div>
        <div className="card card-pad">
          <div className="kpi-label">Session</div>
          <div className="mono" style={{ marginTop: 14, fontSize: 12, wordBreak: "break-all" }}>{session?.passportId || "passport-demo"}</div>
          <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>Expires: {session?.expiresAt ? new Date(session.expiresAt).toLocaleString() : "—"}</div>
        </div>
      </div>
    </div>
  );
}
