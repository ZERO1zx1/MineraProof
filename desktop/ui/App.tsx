import { useCallback, useEffect, useMemo, useState } from "react";
import AppShell from "./shell/AppShell";
import CommandSearchModal from "./shell/CommandSearchModal";
import RemoteQrLogin from "./login/RemoteQrLogin";
import UsbNfcTapBanner from "./login/UsbNfcTapBanner";
import OverviewDashboard from "./overview/OverviewDashboard";
import NativePdfVerifier from "./verify/NativePdfVerifier";
import CsvImportWizard from "./weighbridge/CsvImportWizard";
import EmployeeProfileView from "./profile/EmployeeProfileView";
import ActiveSessionsList from "./profile/ActiveSessionsList";
import SettingsLayout from "./settings/SettingsLayout";
import ConflictResolverDrawer from "./sync/ConflictResolverDrawer";
import { invokeCmd } from "./lib/api";
import type { Screen, SyncState, UserSession } from "./lib/types";

const screenTitles: Record<Screen, string> = {
  login: "Нэвтрэлт",
  overview: "Overview",
  verify: "PDF Verifier",
  weighbridge: "Weighbridge",
  audit: "Audit Log",
  profile: "Profile",
  settings: "Settings",
};

export default function App() {
  const [screen, setScreen] = useState<Screen>("login");
  const [session, setSession] = useState<UserSession | null>(null);
  const [syncState, setSyncState] = useState<SyncState>("OFFLINE_LOCAL");
  const [searchOpen, setSearchOpen] = useState(false);
  const [conflictOpen, setConflictOpen] = useState(false);
  const [nfcReaderPresent, setNfcReaderPresent] = useState(false);

  useEffect(() => {
    (async () => {
      try {
        const s = await invokeCmd<UserSession | null>("vault_load_session");
        if (s && s.accessToken) {
          setSession(s);
          setScreen("overview");
          setSyncState("ONLINE");
        }
      } catch {
        // Running in browser dev without tauri runtime - stay on login.
      }
    })();
  }, []);

  useEffect(() => {
    const t = setInterval(async () => {
      try {
        const readers = await invokeCmd<Array<{ name: string; hasCard: boolean }>>("nfc_list_readers");
        setNfcReaderPresent(readers.length > 0);
      } catch {
        // ignore outside tauri / no pcsc
      }
    }, 5000);
    return () => clearInterval(t);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((v) => !v);
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v" && screen !== "login") {
        // Ctrl+V is used by PDF verifier screen; let it handle paste when active.
        if (screen !== "verify") {
          e.preventDefault();
          setScreen("verify");
        }
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        // Local save hint - screens handle their own save; here we prevent browser save dialog.
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [screen]);

  const onLogin = useCallback((s: UserSession) => {
    setSession(s);
    setScreen("overview");
    setSyncState("ONLINE");
  }, []);

  const onLogout = useCallback(async () => {
    try { await invokeCmd("vault_wipe"); } catch { /* ignore */ }
    setSession(null);
    setScreen("login");
    setSyncState("OFFLINE_LOCAL");
  }, []);

  const content = useMemo(() => {
    if (screen === "login") {
      return (
        <RemoteQrLogin
          onLogin={onLogin}
          nfcBanner={<UsbNfcTapBanner visible={nfcReaderPresent} />}
        />
      );
    }
    if (screen === "overview") return <OverviewDashboard />;
    if (screen === "verify") return <NativePdfVerifier />;
    if (screen === "weighbridge") return <CsvImportWizard />;
    if (screen === "audit") return <AuditPlaceholder onOpenConflicts={() => setConflictOpen(true)} />;
    if (screen === "profile") return (
      <div className="stack">
        <EmployeeProfileView session={session} />
        <ActiveSessionsList token={session?.accessToken} />
      </div>
    );
    if (screen === "settings") return <SettingsLayout onWipe={onLogout} />;
    return null;
  }, [screen, onLogin, nfcReaderPresent, session, onLogout]);

  if (screen === "login") {
    return (
      <>
        {content}
        {searchOpen && <CommandSearchModal onClose={() => setSearchOpen(false)} onNavigate={(s) => { setScreen(s); setSearchOpen(false); }} />}
      </>
    );
  }

  return (
    <>
      <AppShell
        screen={screen}
        onNavigate={setScreen}
        syncState={syncState}
        onSyncClick={() => setConflictOpen(true)}
        onSearchClick={() => setSearchOpen(true)}
        userName={session?.fullName || "User"}
        userRole={session?.role || "—"}
      >
        {content}
      </AppShell>
      {searchOpen && <CommandSearchModal onClose={() => setSearchOpen(false)} onNavigate={(s) => { setScreen(s); setSearchOpen(false); }} />}
      {conflictOpen && <ConflictResolverDrawer onClose={() => setConflictOpen(false)} syncState={syncState} />}
    </>
  );
}

function AuditPlaceholder({ onOpenConflicts }: { onOpenConflicts: () => void }) {
  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Audit Log</h1>
          <p className="page-sub">Append-only hash chain audit trail. Verify integrity locally and inspect sync conflicts.</p>
        </div>
        <button className="btn" onClick={onOpenConflicts}>Open Conflict Drawer</button>
      </div>
      <div className="panel">
        <div className="panel-head"><span className="panel-title">Recent Audit Events</span><span className="badge blue">CHAIN READY</span></div>
        <table className="table">
          <thead><tr><th>Seq</th><th>Event</th><th>Actor</th><th>Entity</th><th>Hash</th><th>Time</th></tr></thead>
          <tbody>
            {[
              ["00124", "LOT_REVISION_CREATED", "B. Bat-Erdene", "LOT-2026-014 / Rev.2", "8f2a…c91d", "2026-12-01 09:14:22"],
              ["00123", "PDF_HASH_VERIFIED", "B. Bat-Erdene", "LOT-2026-014", "a10b…77ef", "2026-12-01 09:12:08"],
              ["00122", "SESSION_LOGIN", "B. Bat-Erdene", "DESKTOP · Arch Linux", "7cc1…20ab", "2026-12-01 09:00:01"],
            ].map((r) => (
              <tr key={r[0]}>
                <td className="mono">{r[0]}</td><td><span className="badge gray">{r[1]}</span></td><td>{r[2]}</td><td className="mono">{r[3]}</td><td className="mono muted">{r[4]}</td><td className="mono muted">{r[5]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
