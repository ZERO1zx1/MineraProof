import { useEffect, useState } from "react";
import type { Screen } from "../lib/types";

interface Props {
  onClose: () => void;
  onNavigate: (s: Screen) => void;
}

const items: Array<{ kind: string; label: string; screen: Screen }> = [
  { kind: "SCREEN", label: "Overview Dashboard", screen: "overview" },
  { kind: "SCREEN", label: "PDF Verifier", screen: "verify" },
  { kind: "SCREEN", label: "Weighbridge Import", screen: "weighbridge" },
  { kind: "SCREEN", label: "Audit Log", screen: "audit" },
  { kind: "SCREEN", label: "Profile & Sessions", screen: "profile" },
  { kind: "SCREEN", label: "Settings", screen: "settings" },
  { kind: "LOT", label: "LOT-2026-014 · ACTIVE · Rev.2", screen: "overview" },
  { kind: "LOT", label: "LOT-2026-013 · HOLD · Rev.1", screen: "overview" },
  { kind: "CMD", label: "Verify PDF (Ctrl+V)", screen: "verify" },
];

export default function CommandSearchModal({ onClose, onNavigate }: Props) {
  const [q, setQ] = useState("");
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const filtered = items.filter((i) => i.label.toLowerCase().includes(q.toLowerCase()));

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <input
          className="modal-input"
          autoFocus
          placeholder="Search lots, contracts, files, commands..."
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        <div className="modal-results">
          {filtered.map((item, idx) => (
            <div key={idx} className="modal-item" onClick={() => onNavigate(item.screen)}>
              <span className="kind">{item.kind}</span>
              <span className="label">{item.label}</span>
            </div>
          ))}
          {filtered.length === 0 && <div className="empty">No results</div>}
        </div>
      </div>
    </div>
  );
}
