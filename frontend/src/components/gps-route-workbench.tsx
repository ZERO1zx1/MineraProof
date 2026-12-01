"use client";

import { useRef, useState, type FormEvent } from "react";
import { signPayload } from "@/lib/browser-signer";
import { gpsRouteWindow, parseRouteCoordinates } from "@/lib/gps-route-form";

type Plan = {
  driver_user_id: string;
  coordinates: [number, number][];
  starts_at_utc: string;
  ends_at_utc: string;
  corridor_m: number;
  max_gap_seconds: number;
};
type Assessment = { status: "VERIFIED" | "INSUFFICIENT_EVIDENCE"; checkpoint_count: number; reasons?: string[] };
type RouteState = { route: Plan | null; assessment: Assessment | null; assigned_driver_user_id?: string | null };
type Phase = "idle" | "loading" | "ready" | "error";

const reasons: Record<string, string> = {
  START_NOT_OBSERVED: "Эхлэх цэгийн нотолгоо алга.",
  DESTINATION_NOT_OBSERVED: "Хүрэх цэгийн нотолгоо алга.",
  CHECKPOINT_LIMIT_EXCEEDED: "Хэт олон GPS цэг ирсэн.",
  TIME_GAP_TOO_LARGE: "GPS цэг хоорондын хугацаа хэт урт.",
  OUTSIDE_PLANNED_CORRIDOR: "Төлөвлөсөн коридорт явсныг GPS цэгүүд бүрэн нотолсонгүй.",
  NOT_ENOUGH_CHECKPOINTS: "GPS цэг хүрэлцээгүй.",
  ACCURACY_TOO_LOW: "GPS хэмжилтийн нарийвчлал хүрэлцээгүй.",
  AMBIGUOUS_TIMESTAMPS: "GPS цэгүүдийн цагийн дараалал тодорхойгүй байна.",
  ROUTE_PROGRESS_IMPLAUSIBLE: "Хөдөлгөөний зам, хугацаа хоорондоо тохирохгүй байна.",
};
function localTime(utc: string) {
  return new Date(utc).toLocaleString("mn-MN", { timeZone: "Asia/Ulaanbaatar" });
}

export function GpsRouteWorkbench({ lotId, isOperator, busy, run }: {
  lotId: string;
  isOperator: boolean;
  busy: boolean;
  run: (path: string, init?: RequestInit) => Promise<unknown>;
}) {
  const path = `lots/${lotId}/gps/route`;
  const [phase, setPhase] = useState<Phase>("idle");
  const [data, setData] = useState<RouteState | null>(null);
  const [driverId, setDriverId] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const [notice, setNotice] = useState("");
  const [editing, setEditing] = useState(false);
  const running = useRef(false);
  const disabled = busy || working || phase === "loading";

  async function load() {
    if (running.current || disabled) return;
    running.current = true;
    setPhase("loading");
    setNotice("");
    setEditing(false);
    try {
      const state = await run(path) as RouteState | null;
      if (!state || !("route" in state)) throw new Error("GPS_ROUTE_UNAVAILABLE");
      setData(state);
      if (isOperator) {
        let assigned = state.assigned_driver_user_id ?? state.route?.driver_user_id ?? null;
        if (!assigned && !("assigned_driver_user_id" in state)) {
          const detail = await run(`lots/${lotId}`) as { driver_user_id?: string } | null;
          assigned = detail?.driver_user_id ?? null;
        }
        setDriverId(assigned);
      }
      setPhase("ready");
    } catch {
      setData(null);
      setPhase("error");
    } finally {
      running.current = false;
    }
  }

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!driverId || disabled || running.current) return;
    const form = new FormData(event.currentTarget);
    const coordinates = parseRouteCoordinates(String(form.get("coordinates")));
    const window = gpsRouteWindow(String(form.get("starts")), String(form.get("ends")));
    if (!coordinates || !window) {
      setNotice("Координатыг уртраг, өргөрөг дарааллаар, мөр бүрт нэг цэгээр оруулна уу. Хугацаа ирээдүйд эхэлж, 72 цагаас хэтрэхгүй байна.");
      return;
    }
    const plan = {
      driver_user_id: driverId, coordinates, ...window,
      corridor_m: Number(form.get("corridor_m")), max_gap_seconds: Number(form.get("max_gap_seconds")),
    };
    running.current = true;
    setWorking(true);
    setNotice("");
    try {
      const route_sig = await signPayload({ action: "PLAN_GPS_ROUTE_V1", lot_id: lotId, ...plan });
      const result = await run(path, {
        method: "POST", headers: { "content-type": "application/json" },
        body: JSON.stringify({ ...plan, route_sig }),
      }) as RouteState | null;
      if (!result?.route) {
        setNotice("Төлөвлөгөөг хадгалсангүй. Ачилтад оноосон жолооч, хугацаа болон үйлдлийн хариуг шалгана уу.");
        return;
      }
      setData(result);
      setEditing(false);
    } catch {
      setNotice("Гарын үсэг үүсгэсэнгүй. Төхөөрөмжийн түлхүүрээ шалгана уу.");
    } finally {
      running.current = false;
      setWorking(false);
    }
  }

  async function assess() {
    if (disabled || running.current) return;
    running.current = true;
    setWorking(true);
    setNotice("");
    try {
      const assessment = await run(`lots/${lotId}/gps/assess`, { method: "POST" }) as Assessment | null;
      if (assessment?.status !== "VERIFIED" && assessment?.status !== "INSUFFICIENT_EVIDENCE") {
        setNotice("Замын бүртгэлийг үнэлж чадсангүй. Төлөвлөсөн хугацаа, хүчинтэй гэрээ болон үйлдлийн хариуг шалгана уу.");
        return;
      }
      setData((previous) => previous ? { ...previous, assessment } : null);
    } finally {
      running.current = false;
      setWorking(false);
    }
  }

  const route = data?.route;
  const assessment = data?.assessment;
  return (
    <section className="panel form-stack" aria-labelledby="gps-route-title">
      <h2 id="gps-route-title">Төлөвлөсөн зам ба GPS бүртгэл</h2>
      <p className="muted">GPS цэгийг урьдчилан тохирсон зам, хугацаатай тулгана. Энэ нь гаалийн зөвшөөрөл эсвэл биет ачилтын баталгаа биш.</p>
      <div className="inline-actions"><button type="button" className="button secondary" onClick={load} disabled={disabled}>
        {phase === "idle" ? "Замын төлөвлөгөө нээх" : "Төлөв шинэчлэх"}
      </button></div>
      {phase === "loading" && <p role="status">Төлөвлөгөө уншиж байна…</p>}
      {working && <p role="status">Үйлдлийг боловсруулж байна…</p>}
      {phase === "error" && <p className="banner warning" role="alert">Төлөвлөгөөг уншиж чадсангүй. Дахин оролдоно уу.</p>}
      {notice && <p className="banner warning" role="alert">{notice}</p>}
      {phase === "ready" && !route && <p role="status">Энэ ачилтад замын төлөвлөгөө одоогоор алга.</p>}
      {route && (
        <div className="form-stack">
          <p>{localTime(route.starts_at_utc)} – {localTime(route.ends_at_utc)} · Улаанбаатарын цаг</p>
          <p>Замын {route.coordinates.length} цэг · Хазайлт {route.corridor_m} м · GPS цэгийн хамгийн их завсар {route.max_gap_seconds} сек</p>
          <details><summary>Замын цэгүүд (уртраг, өргөрөг)</summary><ol>
            {route.coordinates.map(([lon, lat], i) => <li key={i} className="mono">{lon}, {lat}</li>)}
          </ol></details>
        </div>
      )}
      {assessment && <div role="status" className={`banner ${assessment.status === "VERIFIED" ? "success" : "warning"}`}>
        <strong>{assessment.status === "VERIFIED" ? "GPS бүртгэл замын шалгуурыг хангасан." : "Замыг батлах GPS нотолгоо хүрэлцсэнгүй."}</strong>
        <p>Шалгасан цэг: {assessment.checkpoint_count}</p>
        {!!assessment.reasons?.length && <ul>{assessment.reasons.map((reason) => <li key={reason}>{reasons[reason] ?? reason}</li>)}</ul>}
      </div>}
      {isOperator && phase === "ready" && <>
        {!driverId && <p className="muted">Эхлээд ачилтад жолооч оноогоод төлөвийг шинэчилнэ үү.</p>}
        <div className="inline-actions">
          {driverId && assessment?.status !== "VERIFIED" && <button className="button secondary" type="button" disabled={disabled} onClick={() => setEditing(!editing)}>
            {editing ? "Засахаа болих" : route ? "Төлөвлөгөө шинэчлэх" : "Замын төлөвлөгөө оруулах"}
          </button>}
          {route && assessment?.status !== "VERIFIED" && <button className="button secondary" type="button" disabled={disabled} onClick={assess}>
            Замын хугацаа дууссаны дараа GPS цэгүүдийг шалгах
          </button>}
        </div>
        {editing && <form className="form-stack" onSubmit={save}>
          <div className="field">
            <label htmlFor="route-coordinates">Замын цэгүүд: уртраг, өргөрөг (2–128 мөр)</label>
            <textarea id="route-coordinates" name="coordinates" rows={5} required maxLength={6000}
              placeholder={"106.917, 47.918\n106.960, 47.901"} defaultValue={route?.coordinates.map((point) => point.join(", ")).join("\n")} />
          </div>
          <div className="field"><label htmlFor="route-starts">Эхлэх хугацаа (Улаанбаатар)</label><input id="route-starts" name="starts" type="datetime-local" required /></div>
          <div className="field"><label htmlFor="route-ends">Дуусах хугацаа (Улаанбаатар)</label><input id="route-ends" name="ends" type="datetime-local" required /></div>
          <div className="field"><label htmlFor="route-corridor">Зөвшөөрөх хазайлт (м)</label><input id="route-corridor" name="corridor_m" type="number" min={150} max={2000} defaultValue={route?.corridor_m ?? 200} required /></div>
          <div className="field"><label htmlFor="route-gap">GPS цэгийн хамгийн их завсар (сек)</label><input id="route-gap" name="max_gap_seconds" type="number" min={30} max={300} defaultValue={route?.max_gap_seconds ?? 120} required /></div>
          <button className="button primary" disabled={disabled}>Замын төлөвлөгөөнд гарын үсэг зурж хадгалах</button>
        </form>}
      </>}
    </section>
  );
}
