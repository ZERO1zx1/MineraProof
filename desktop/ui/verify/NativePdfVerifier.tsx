import { useCallback, useEffect, useRef, useState } from "react";
import { invokeCmd } from "../lib/api";

type VerifyStatus = "VERIFIED" | "SUPERSEDED" | "TAMPERED" | "VOIDED" | "LOCAL_OK" | "INVALID";

interface VerifyReport {
  sha256: string;
  byteLen: number;
  hasPdfHeader: boolean;
  hasCleanEof: boolean;
  byteRangePresent: boolean;
  byteRangeSane: boolean;
  localStatus: string;
  matchesExpected: boolean | null;
  expectedSha256: string | null;
}

interface HistoryItem {
  fileName: string;
  status: VerifyStatus;
  sha256: string;
  at: string;
  report: VerifyReport;
}

export default function NativePdfVerifier() {
  const [drag, setDrag] = useState(false);
  const [current, setCurrent] = useState<HistoryItem | null>(null);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [expected, setExpected] = useState("");
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  const verifyPath = useCallback(async (path: string, fileName?: string) => {
    setBusy(true);
    try {
      const res = await invokeCmd<{ fileName: string; report: VerifyReport }>("hash_local_pdf", {
        path,
        expectedSha256: expected.trim() || null,
      });
      const report = res.report;
      const status = mapStatus(report);
      const item: HistoryItem = {
        fileName: fileName || res.fileName || path.split(/[\\/]/).pop() || "document.pdf",
        status,
        sha256: report.sha256,
        at: new Date().toLocaleString(),
        report,
      };
      setCurrent(item);
      setHistory((h) => [item, ...h].slice(0, 10));
    } catch (e: any) {
      const msg = String(e?.message || e);
      setCurrent({
        fileName: fileName || path,
        status: "INVALID",
        sha256: "",
        at: new Date().toLocaleString(),
        report: {
          sha256: "", byteLen: 0, hasPdfHeader: false, hasCleanEof: false, byteRangePresent: false,
          byteRangeSane: false, localStatus: "ERROR", matchesExpected: null, expectedSha256: null,
        },
      });
      console.error(msg);
    } finally {
      setBusy(false);
    }
  }, [expected]);

  const onDrop = useCallback(async (e: React.DragEvent) => {
    e.preventDefault();
    setDrag(false);
    const file = e.dataTransfer.files?.[0];
    if (!file) return;
    // In Tauri webview, File may have path; in browser dev, fallback not available.
    const path = (file as any).path as string | undefined;
    if (path) await verifyPath(path, file.name);
    else alert("Browser dev горимд файлын зам олдсонгүй. Tauri апп дотор drag-drop ашиглана уу.");
  }, [verifyPath]);

  const onPick = useCallback(async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const path = (file as any).path as string | undefined;
    if (path) await verifyPath(path, file.name);
    else alert("Browser dev горимд файлын зам олдсонгүй. Tauri апп дотор сонгоно уу.");
  }, [verifyPath]);

  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      // Ctrl+V with file path text in clipboard is a simple dev convenience; real file paste
      // is handled by Tauri drag-drop/file dialog in production.
      const text = e.clipboardData?.getData("text/plain")?.trim();
      if (text && text.toLowerCase().endsWith(".pdf") && (text.startsWith("/") || text.match(/^[A-Z]:\\/i))) {
        e.preventDefault();
        await verifyPath(text);
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [verifyPath]);

  return (
    <div>
      <div className="page-header">
        <div>
          <h1 className="page-title">PDF Verifier</h1>
          <p className="page-sub">Native Rust SHA-256 + %PDF-/%%EOF/ByteRange shadow-attack checks. &lt;5ms local integrity signal.</p>
        </div>
      </div>

      <div className="split-2">
        <div className="stack">
          <div className="panel">
            <div className="panel-head"><span className="panel-title">Drop PDF / Ctrl+V</span><span className="muted" style={{ fontSize: 12 }}>Native hash_local_pdf</span></div>
            <div className="panel-body stack">
              <div
                className={`dropzone ${drag ? "active" : ""}`}
                onDragOver={(e) => { e.preventDefault(); setDrag(true); }}
                onDragLeave={() => setDrag(false)}
                onDrop={onDrop}
                onClick={() => inputRef.current?.click()}
              >
                <div className="dropzone-title">{busy ? "Шалгаж байна..." : "PDF файл чирж оруулах эсвэл сонгох"}</div>
                <div className="dropzone-sub">Drag-Drop · Click · Ctrl+V path. Local Rust SHA-256, no browser upload.</div>
                <input ref={inputRef} type="file" accept="application/pdf,.pdf" style={{ display: "none" }} onChange={onPick} />
              </div>
              <div className="field">
                <label>Expected SHA-256 (optional, compare)</label>
                <input className="input mono" placeholder="64 hex chars..." value={expected} onChange={(e) => setExpected(e.target.value)} />
              </div>
            </div>
          </div>

          <div className="panel">
            <div className="panel-head"><span className="panel-title">Recent Checks</span></div>
            {history.length === 0 ? <div className="empty">No files checked yet.</div> : (
              <table className="table">
                <thead><tr><th>File</th><th>Status</th><th>SHA-256</th><th>Time</th></tr></thead>
                <tbody>
                  {history.map((h, i) => (
                    <tr key={i} onClick={() => setCurrent(h)} style={{ cursor: "pointer" }}>
                      <td>{h.fileName}</td>
                      <td><span className={`badge ${statusTone(h.status)}`}>{h.status}</span></td>
                      <td className="mono muted">{h.sha256.slice(0, 16)}…</td>
                      <td className="muted">{h.at}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>

        <div className="panel">
          <div className="panel-head"><span className="panel-title">Verification Result</span>{current && <span className={`badge ${statusTone(current.status)}`}>{current.status}</span>}</div>
          {!current ? <div className="empty">Select or drop a PDF to see verification details.</div> : (
            <div className="verify-result">
              <div className="verify-status">
                <div className={`verify-icon ${iconTone(current.status)}`}>{iconChar(current.status)}</div>
                <div>
                  <h3>{current.status}</h3>
                  <p>{current.fileName} · {current.report.byteLen.toLocaleString()} bytes</p>
                </div>
              </div>
              <dl className="kv">
                <dt>SHA-256</dt><dd>{current.report.sha256 || "—"}</dd>
                <dt>%PDF- header</dt><dd>{current.report.hasPdfHeader ? "PASS" : "FAIL"}</dd>
                <dt>%%EOF clean</dt><dd>{current.report.hasCleanEof ? "PASS" : "FAIL (possible shadow attack)"}</dd>
                <dt>ByteRange</dt><dd>{current.report.byteRangePresent ? (current.report.byteRangeSane ? "PRESENT / SANE" : "PRESENT / SUSPICIOUS") : "NOT PRESENT"}</dd>
                <dt>Local status</dt><dd>{current.report.localStatus}</dd>
              </dl>
              {(current.report.expectedSha256 || expected.trim()) && (
                <div className="hash-compare">
                  <div className={`hash-row ${current.report.matchesExpected ? "match" : ""}`}>
                    <span>Expected</span><span>{current.report.expectedSha256 || expected.trim()}</span>
                  </div>
                  <div className={`hash-row ${current.report.matchesExpected ? "match" : ""}`}>
                    <span>Actual</span><span>{current.report.sha256}</span>
                  </div>
                </div>
              )}
              <details style={{ marginTop: 20 }}>
                <summary className="details-toggle">Техникийн дэлгэрэнгүй ▸</summary>
                <pre className="details-pre">{JSON.stringify(current.report, null, 2)}</pre>
              </details>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function mapStatus(r: VerifyReport): VerifyStatus {
  if (r.matchesExpected === false) return "TAMPERED";
  if (r.localStatus === "INVALID_HEADER" || r.localStatus === "INVALID_EOF" || r.localStatus === "SUSPICIOUS_BYTE_RANGE") return "TAMPERED";
  if (r.matchesExpected === true) return "VERIFIED";
  return "LOCAL_OK";
}
function statusTone(s: VerifyStatus) { return s === "VERIFIED" || s === "LOCAL_OK" ? "green" : s === "SUPERSEDED" ? "amber" : s === "VOIDED" || s === "TAMPERED" || s === "INVALID" ? "red" : "gray"; }
function iconTone(s: VerifyStatus) { return s === "VERIFIED" || s === "LOCAL_OK" ? "ok" : s === "SUPERSEDED" ? "warn" : "bad"; }
function iconChar(s: VerifyStatus) { return s === "VERIFIED" || s === "LOCAL_OK" ? "✓" : s === "SUPERSEDED" ? "!" : "✕"; }
