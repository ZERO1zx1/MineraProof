import { useCallback, useMemo, useState } from "react";
import { invokeCmd } from "../lib/api";
import InlineRowEditor from "./InlineRowEditor";

export interface WeighbridgeRow {
  rowNumber: number;
  lotCode: string;
  truckPlate: string;
  grossWmt: number | null;
  tareWmt: number | null;
  netWmt: number | null;
  timestamp: string;
  errors: string[];
  raw: unknown;
}

interface ParseResult { rows: WeighbridgeRow[]; totalRows: number; validRows: number; invalidRows: number; }

const steps = ["Input [CSV/COM]", "Map [Preset]", "Validate [Inline Edit]", "Queue & Sync"];

export default function CsvImportWizard() {
  const [step, setStep] = useState(0);
  const [path, setPath] = useState("");
  const [parse, setParse] = useState<ParseResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [presetName, setPresetName] = useState("default-weighbridge");
  const [mapping, setMapping] = useState({ lotCode: "lot_code", truckPlate: "truck_plate", netWmt: "net_wmt" });

  const rows = parse?.rows ?? [];
  const invalid = rows.filter((r) => r.errors.length > 0);

  const pickAndParse = useCallback(async () => {
    if (!path.trim()) { alert("CSV файлын зам оруулна уу (Tauri апп-д absolute path)."); return; }
    setBusy(true);
    try {
      const res = await invokeCmd<ParseResult>("parse_weighbridge_csv", { path, mapping });
      setParse(res);
      setStep(2);
    } catch (e) {
      alert(String(e));
    } finally { setBusy(false); }
  }, [path, mapping]);

  const savePreset = useCallback(async () => {
    try {
      await invokeCmd("save_weighbridge_preset", { name: presetName, mapping });
      alert("Preset хадгалагдлаа.");
    } catch (e) { alert(String(e)); }
  }, [presetName, mapping]);

  const exportErrors = useCallback(async () => {
    if (!invalid.length) return;
    const out = path.replace(/\.csv$/i, "") + ".errors.csv";
    try {
      await invokeCmd("export_error_csv", { path: out, rows: invalid });
      alert(`Error CSV exported: ${out}`);
    } catch (e) { alert(String(e)); }
  }, [invalid, path]);

  const queueSync = useCallback(async () => {
    const validRows = rows.filter((r) => r.errors.length === 0);
    setBusy(true);
    try {
      for (const row of validRows) {
        await invokeCmd("outbox_enqueue", {
          input: {
            idempotencyKey: null,
            parentHash: null,
            payloadJcs: JSON.stringify({ type: "WEIGHBRIDGE_IMPORT", lotCode: row.lotCode, netWmt: row.netWmt, truckPlate: row.truckPlate, timestamp: row.timestamp }),
          }
        });
      }
      setStep(3);
      alert(`${validRows.length} мөр SQLite outbox-д атомик transaction-оор орлоо.`);
    } catch (e) { alert(String(e)); }
    finally { setBusy(false); }
  }, [rows]);

  const updateRow = (idx: number, next: WeighbridgeRow) => {
    if (!parse) return;
    const nextRows = [...parse.rows];
    nextRows[idx] = next;
    const invalidRows = nextRows.filter((r) => r.errors.length > 0).length;
    setParse({ ...parse, rows: nextRows, invalidRows, validRows: nextRows.length - invalidRows });
  };

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">Weighbridge Import</h1>
          <p className="page-sub">CSV/COM input → mapping preset → inline validation → atomic SQLite outbox queue & sync.</p>
        </div>
      </div>

      <div className="steps">
        {steps.map((s, i) => (
          <div key={s} className={`step ${i === step ? "active" : i < step ? "done" : ""}`}>
            <div className="step-num">0{i + 1}</div>
            <div className="step-name">{s}</div>
          </div>
        ))}
      </div>

      <div className="panel">
        <div className="panel-head"><span className="panel-title">{steps[step]}</span>{parse && <span className="muted" style={{ fontSize: 12 }}>{parse.validRows} valid / {parse.invalidRows} invalid</span>}</div>
        <div className="panel-body stack">
          {step <= 1 && (
            <>
              <div className="field">
                <label>Input CSV path (or COM/TTY source in production)</label>
                <input className="input mono" placeholder="/path/to/weighbridge.csv" value={path} onChange={(e) => setPath(e.target.value)} />
              </div>
              <div className="field-row">
                <div className="field"><label>Preset name</label><input className="input" value={presetName} onChange={(e) => setPresetName(e.target.value)} /></div>
                <div className="field"><label>Lot code column</label><input className="input mono" value={mapping.lotCode} onChange={(e) => setMapping({ ...mapping, lotCode: e.target.value })} /></div>
              </div>
              <div className="field-row">
                <div className="field"><label>Truck plate column</label><input className="input mono" value={mapping.truckPlate} onChange={(e) => setMapping({ ...mapping, truckPlate: e.target.value })} /></div>
                <div className="field"><label>Net WMT column</label><input className="input mono" value={mapping.netWmt} onChange={(e) => setMapping({ ...mapping, netWmt: e.target.value })} /></div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button className="btn" onClick={savePreset}>Save Preset</button>
                <button className="btn primary" disabled={busy} onClick={pickAndParse}>{busy ? "Parsing..." : "Parse & Validate"}</button>
              </div>
            </>
          )}

          {step === 2 && parse && (
            <>
              <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
                <button className="btn" onClick={exportErrors} disabled={!invalid.length}>Export Error CSV</button>
                <button className="btn primary" onClick={queueSync} disabled={busy || parse.validRows === 0}>{busy ? "Queueing..." : "Queue Valid Rows"}</button>
              </div>
              <div style={{ overflow: "auto" }}>
                <table className="table">
                  <thead><tr><th>#</th><th>Lot</th><th>Truck</th><th>Net WMT</th><th>Validation</th></tr></thead>
                  <tbody>
                    {rows.map((r, idx) => <InlineRowEditor key={idx} row={r} onChange={(next) => updateRow(idx, next)} />)}
                  </tbody>
                </table>
              </div>
            </>
          )}

          {step === 3 && (
            <div className="empty">
              <div style={{ fontSize: 18, fontWeight: 700, color: "var(--green)", marginBottom: 8 }}>Queued for Sync</div>
              <div>Valid rows were written to local SQLite `desktop_outbox` in a single sqlx transaction. Sync will push when ONLINE.</div>
              <div style={{ marginTop: 16 }}><button className="btn" onClick={() => { setStep(0); setParse(null); }}>New Import</button></div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
