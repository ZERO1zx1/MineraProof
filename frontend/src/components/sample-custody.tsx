"use client";

import { useRef, useState, type FormEvent } from "react";
import { signPayload } from "@/lib/browser-signer";

type CustodyRole = "MINE_OPERATOR" | "DRIVER" | "LAB_AUDITOR";
type Sample = {
  sample_code: string;
  seal_code: string;
  holder_user_id: string;
  pending: { offer_id: string; to_user_id: string } | null;
};
type Registry = {
  truncated?: boolean;
  items: Sample[];
  candidates: { driver_user_id: string | null; lab_user_id: string | null };
};
type HistoryEvent = { seq: number; event: string; created_at: string };
type Phase = "idle" | "loading" | "ready" | "error";
type Action = "register" | "offer" | "accept" | "cancel";

const events: Record<string, string> = {
  SAMPLE_REGISTERED: "Дээж бүртгэсэн",
  SAMPLE_TRANSFER_OFFERED: "Шилжүүлэх хүсэлт илгээсэн",
  SAMPLE_TRANSFER_ACCEPTED: "Дээж хүлээн авсан",
  SAMPLE_TRANSFER_CANCELLED: "Шилжүүлэх хүсэлт цуцалсан",
};

export function SampleCustody({ lotId, userId, role, busy, run }: {
  lotId: string;
  userId: string;
  role: CustodyRole;
  busy: boolean;
  run: (path: string, init?: RequestInit) => Promise<unknown>;
}) {
  const base = `lots/${lotId}/samples`;
  const [phase, setPhase] = useState<Phase>("idle");
  const [registry, setRegistry] = useState<Registry | null>(null);
  const [working, setWorking] = useState(false);
  const actionPending = useRef(false);
  const [notice, setNotice] = useState<{ kind: "success" | "warning"; message: string } | null>(null);
  const [history, setHistory] = useState<{ code: string; items: HistoryEvent[]; truncated: boolean } | null>(null);
  const [historyLoading, setHistoryLoading] = useState(false);
  const disabled = busy || working || phase === "loading" || historyLoading;

  async function reload() {
    setPhase("loading");
    const value = await run(base) as Registry | null;
    if (!value || !Array.isArray(value.items) || !value.candidates) {
      setRegistry(null);
      setPhase("error");
      return;
    }
    setRegistry(value);
    setPhase("ready");
  }

  async function showHistory(code: string) {
    setHistoryLoading(true);
    setHistory(null);
    setNotice(null);
    try {
      const value = await run(`${base}/${encodeURIComponent(code)}`) as { events?: HistoryEvent[]; truncated?: boolean } | null;
      if (!value || !Array.isArray(value.events)) {
        setNotice({ kind: "warning", message: "Шилжилтийн түүхийг уншиж чадсангүй." });
        return;
      }
      setHistory({ code, items: value.events, truncated: value.truncated === true });
    } finally {
      setHistoryLoading(false);
    }
  }

  async function change(action: Action, code: string, fields: Record<string, string>) {
    if (disabled || actionPending.current) return false;
    actionPending.current = true;
    setWorking(true);
    setNotice(null);
    setHistory(null);
    try {
      const event = {
        register: "SAMPLE_REGISTERED", offer: "SAMPLE_TRANSFER_OFFERED",
        accept: "SAMPLE_TRANSFER_ACCEPTED", cancel: "SAMPLE_TRANSFER_CANCELLED",
      }[action];
      const signature = await signPayload({ event, lot_id: lotId, sample_code: code, ...fields });
      const path = action === "register" ? base : `${base}/${encodeURIComponent(code)}/${action}`;
      const result = await run(path, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ ...(action === "register" ? { sample_code: code } : {}), ...fields, signature }),
      });
      if (!result) {
        setNotice({ kind: "warning", message: "Үйлдэл батлагдсангүй. Жагсаалтаа шинэчилж, үйлдлийн хариуг шалгана уу." });
        return false;
      }
      await reload();
      setNotice({ kind: "success", message: events[event] });
      return true;
    } catch {
      setNotice({ kind: "warning", message: "Гарын үсэг үүсгэсэнгүй. Төхөөрөмжийн түлхүүрээ шалгана уу." });
      return false;
    } finally {
      actionPending.current = false;
      setWorking(false);
    }
  }

  async function register(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    if (await change("register", String(data.get("sample_code")).trim().toUpperCase(), {
      seal_code: String(data.get("seal_code")).trim().toUpperCase(),
    })) form.reset();
  }

  const nextUser = role === "MINE_OPERATOR" ? registry?.candidates.driver_user_id
    : role === "DRIVER" ? registry?.candidates.lab_user_id : undefined;
  const nextLabel = role === "MINE_OPERATOR" ? "Жолоочид шилжүүлэх" : "Лабораторид шилжүүлэх";
  const lastHolderLabel = (id: string) => id === userId ? "таны бүртгэл дээр"
    : id === registry?.candidates.driver_user_id ? "жолооч дээр"
    : id === registry?.candidates.lab_user_id ? "лабораторид" : "өөр эрх бүхий хэрэглэгч дээр";

  return (
    <section className="panel form-stack" aria-labelledby="sample-custody-title">
      <h2 id="sample-custody-title">Дээжийн хүлээлцэх бүртгэл</h2>
      <p className="muted">Илгээгч санал гаргаж, хүлээн авагч дээж болон лацны кодыг тулгасны дараа өөрийн гарын үсгээр хүлээн авна.</p>
      <div className="inline-actions">
        <button className="button secondary" type="button" disabled={disabled} onClick={reload}>
          {phase === "idle" ? "Дээжийн жагсаалт нээх" : "Жагсаалт шинэчлэх"}
        </button>
      </div>
      {phase === "loading" && <p role="status">Дээжийн жагсаалт уншиж байна…</p>}
      {phase === "error" && <p className="banner warning" role="alert">Дээжийн жагсаалтыг уншиж чадсангүй. Дахин оролдоно уу.</p>}
      {phase === "ready" && registry?.items.length === 0 && <p role="status">Энэ ачилтад дээж бүртгэгдээгүй байна.</p>}
      {registry?.truncated && <p className="muted">Эхний 100 дээжийг харуулж байна.</p>}
      {notice && <p className={`banner ${notice.kind}`} role={notice.kind === "warning" ? "alert" : "status"}>{notice.message}</p>}
      {registry?.items.map((item) => (
        <article className="data-card form-stack" key={item.sample_code}>
          <strong className="mono">{item.sample_code}</strong>
          <p>Лац: <b className="mono">{item.seal_code}</b> · Хариуцагч: {lastHolderLabel(item.holder_user_id)}</p>
          {item.pending && <p className="muted">Хүлээн авах хүсэлт {item.pending.to_user_id === userId ? "танд ирсэн." : "хүлээгдэж байна."}</p>}
          {role === "LAB_AUDITOR" && item.holder_user_id === userId &&
            <p className="muted">Шинжилгээний тайланд дээрх дээжийн кодыг яг хэвээр нь оруулна уу.</p>}
          <div className="inline-actions">
            {item.holder_user_id === userId && !item.pending && nextUser && (
              <button className="button primary" type="button" disabled={disabled}
                onClick={() => change("offer", item.sample_code, { to_user_id: nextUser, offer_id: crypto.randomUUID() })}>{nextLabel}</button>
            )}
            {item.holder_user_id === userId && !item.pending && role !== "LAB_AUDITOR" && !nextUser &&
              <p className="muted">Дараагийн хариуцагчийг ачилтад оноогоогүй байна.</p>}
            {item.pending?.to_user_id === userId && (
              <button className="button primary" type="button" disabled={disabled}
                onClick={() => change("accept", item.sample_code, { offer_id: item.pending!.offer_id })}>Дээж, лац тулгаад хүлээн авах</button>
            )}
            {item.pending && item.holder_user_id === userId && (
              <button className="button secondary" type="button" disabled={disabled}
                onClick={() => change("cancel", item.sample_code, { offer_id: item.pending!.offer_id })}>Хүсэлтийг цуцлах</button>
            )}
            <button className="button secondary" type="button" disabled={disabled} onClick={() => showHistory(item.sample_code)}>Түүх харах</button>
          </div>
        </article>
      ))}
      {historyLoading && <p role="status">Түүхийг уншиж байна…</p>}
      {history && <div className="form-stack"><strong>{history.code} · хүлээлцсэн түүх</strong><ol>
        {history.items.map(({ seq, event, created_at }) => <li key={seq}>{events[event] ?? event} · <time dateTime={created_at}>{new Date(created_at).toLocaleString("mn-MN", { timeZone: "Asia/Ulaanbaatar" })}</time></li>)}
      </ol>{history.truncated && <p className="muted">Сүүлийн 100 үйлдлийг харуулж байна.</p>}</div>}
      {role === "MINE_OPERATOR" && (
        <form className="form-stack" onSubmit={register}>
          <div className="field"><label htmlFor="custody-sample">Дээжийн код</label><input id="custody-sample" name="sample_code" required pattern="[A-Za-z0-9._\\-]+" maxLength={64} spellCheck={false} /></div>
          <div className="field"><label htmlFor="custody-seal">Лацны код</label><input id="custody-seal" name="seal_code" required pattern="[A-Za-z0-9._\\-]+" maxLength={64} spellCheck={false} /></div>
          <button className="button primary" disabled={disabled}>Гарын үсэг зурж дээж бүртгэх</button>
        </form>
      )}
    </section>
  );
}
