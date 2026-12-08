import type { WeighbridgeRow } from "./CsvImportWizard";

export default function InlineRowEditor({
  row, onChange,
}: { row: WeighbridgeRow; onChange: (next: WeighbridgeRow) => void }) {
  const set = (k: keyof WeighbridgeRow, v: any) => onChange({ ...row, [k]: v, errors: [] });
  return (
    <tr>
      <td className="mono muted">{row.rowNumber}</td>
      <td><input className="input" style={{ height: 32, fontSize: 12 }} value={row.lotCode} onChange={(e) => set("lotCode", e.target.value)} /></td>
      <td><input className="input" style={{ height: 32, fontSize: 12 }} value={row.truckPlate} onChange={(e) => set("truckPlate", e.target.value)} /></td>
      <td><input className="input mono" style={{ height: 32, fontSize: 12 }} value={row.netWmt ?? ""} onChange={(e) => set("netWmt", e.target.value === "" ? null : Number(e.target.value))} /></td>
      <td style={{ color: row.errors.length ? "var(--red)" : "var(--green)", fontSize: 12 }}>{row.errors.length ? row.errors.join("; ") : "OK"}</td>
    </tr>
  );
}
