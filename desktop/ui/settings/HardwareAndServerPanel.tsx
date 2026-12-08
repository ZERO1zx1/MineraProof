import { useEffect, useState } from "react";
import { getApiBase, invokeCmd, setApiBase } from "../lib/api";

export default function HardwareAndServerPanel() {
  const [apiBase, setApiBaseState] = useState(getApiBase());
  const [pcscEnabled, setPcscEnabled] = useState(true);
  const [serialPort, setSerialPort] = useState("/dev/ttyUSB0");
  const [baud, setBaud] = useState("9600");
  const [readers, setReaders] = useState<string[]>([]);
  const [ports, setPorts] = useState<string[]>([]);

  useEffect(() => {
    invokeCmd<Array<{ name: string }>>("nfc_list_readers").then((r) => setReaders(r.map((x) => x.name))).catch(() => {});
    invokeCmd<Array<{ portName: string }>>("serial_list_ports").then((r) => setPorts(r.map((x) => x.portName))).catch(() => {});
  }, []);

  return (
    <div className="stack">
      <div className="field">
        <label>API_BASE_URL (Private LAN / Local)</label>
        <div style={{ display: "flex", gap: 8 }}>
          <input className="input mono" value={apiBase} onChange={(e) => setApiBaseState(e.target.value)} placeholder="http://127.0.0.1:8080" />
          <button className="btn primary" onClick={() => { setApiBase(apiBase); alert("API_BASE_URL saved."); }}>Save</button>
        </div>
        <div style={{ fontSize: 12, color: "var(--text-dim)" }}>Allowed local/private origins only. TLS pin validation is enforced by Rust HTTP bridge in production config.</div>
      </div>

      <div className="divider" />

      <div className="field-row">
        <div className="field">
          <label>USB PC/SC NFC Reader</label>
          <select className="input" value={pcscEnabled ? "on" : "off"} onChange={(e) => setPcscEnabled(e.target.value === "on")}>
            <option value="on">Enabled (ACR122U / ACR1252U)</option>
            <option value="off">Disabled</option>
          </select>
          <div style={{ fontSize: 12, color: "var(--text-dim)" }}>Detected: {readers.length ? readers.join(", ") : "no readers"}</div>
        </div>
        <div className="field">
          <label>Private CA TLS Pin</label>
          <input className="input mono" placeholder="SHA-256 fingerprint (optional)" />
        </div>
      </div>

      <div className="field-row">
        <div className="field">
          <label>Weighbridge Serial Port (COM/TTY)</label>
          <input className="input mono" value={serialPort} onChange={(e) => setSerialPort(e.target.value)} list="serial-ports" />
          <datalist id="serial-ports">{ports.map((p) => <option key={p} value={p} />)}</datalist>
        </div>
        <div className="field">
          <label>Baud Rate</label>
          <select className="input" value={baud} onChange={(e) => setBaud(e.target.value)}>
            {['4800','9600','19200','38400','57600','115200'].map((b) => <option key={b} value={b}>{b}</option>)}
          </select>
        </div>
      </div>
    </div>
  );
}
