import type { ReactNode } from "react";
import type { Screen, SyncState } from "../lib/types";
import SyncStatusBar from "../sync/SyncStatusBar";

interface Props {
  screen: Screen;
  onNavigate: (s: Screen) => void;
  syncState: SyncState;
  onSyncClick: () => void;
  onSearchClick: () => void;
  userName: string;
  userRole: string;
  children: ReactNode;
}

const nav: Array<{ id: Screen; label: string; icon: string }> = [
  { id: "overview", label: "Overview", icon: "◫" },
  { id: "verify", label: "PDF Verifier", icon: "⎘" },
  { id: "weighbridge", label: "Weighbridge", icon: "⚖" },
  { id: "audit", label: "Audit Log", icon: "⧉" },
];

export default function AppShell({ screen, onNavigate, syncState, onSyncClick, onSearchClick, userName, userRole, children }: Props) {
  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><span className="brand-dot" />MineraProof</div>
          <div className="brand-sub">Private LAN · Mine HQ</div>
        </div>
        <nav className="nav">
          {nav.map((item) => (
            <button
              key={item.id}
              className={`nav-item ${screen === item.id ? "active" : ""}`}
              onClick={() => onNavigate(item.id)}
            >
              <span className="nav-icon">{item.icon}</span>
              {item.label}
            </button>
          ))}
        </nav>
        <div className="sidebar-spacer" />
        <div className="sidebar-footer">
          <button className={`nav-item ${screen === "settings" ? "active" : ""}`} onClick={() => onNavigate("settings")}>
            <span className="nav-icon">⚙</span>Settings
          </button>
          <div className={`user-row ${screen === "profile" ? "active" : ""}`} onClick={() => onNavigate("profile")}>
            <div className="avatar">{initials(userName)}</div>
            <div className="user-meta">
              <div className="user-name">{userName}</div>
              <div className="user-role">{userRole}</div>
            </div>
          </div>
        </div>
      </aside>

      <div className="main-area">
        <header className="topbar">
          <button className="search-trigger" onClick={onSearchClick}>
            <span>⌕</span>
            <span>Search lots, contracts, files...</span>
            <span className="kbd">Ctrl+K</span>
          </button>
          <div className="topbar-right">
            <SyncStatusBar state={syncState} onClick={onSyncClick} />
          </div>
        </header>
        <main className="content">{children}</main>
      </div>
    </div>
  );
}

function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("") || "MP";
}
