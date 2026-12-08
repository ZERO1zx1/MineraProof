import type { SyncState } from "../lib/types";

const labels: Record<SyncState, string> = {
  ONLINE: "ONLINE",
  RECONNECTING: "RECONNECTING",
  OFFLINE_LOCAL: "OFFLINE LOCAL",
  RESYNCING: "RESYNCING",
  ERROR_NEEDS_ACTION: "ERROR NEEDS ACTION",
};

const cls: Record<SyncState, string> = {
  ONLINE: "online",
  RECONNECTING: "syncing",
  OFFLINE_LOCAL: "offline",
  RESYNCING: "syncing",
  ERROR_NEEDS_ACTION: "error",
};

export default function SyncStatusBar({ state, onClick }: { state: SyncState; onClick: () => void }) {
  return (
    <button className={`sync-pill ${cls[state]}`} onClick={onClick} title="Open sync/conflict drawer">
      <span className="sync-dot" />
      <span>{labels[state]}</span>
    </button>
  );
}
