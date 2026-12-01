"use client";

import { type FormEvent, useCallback, useState } from "react";
import { AssayPdfPreview } from "@/components/assay-pdf-preview";
import { approvedAssay, editAssayField, manualAssayReady, readAssayDraft } from "@/lib/assay-review";
import { signPayload } from "@/lib/browser-signer";
import { canonicalBytes, sha256, toHex } from "@/lib/crypto-jcs";

const MAX_PDF_BYTES = 50 * 1024 * 1024;
type Draft = NonNullable<ReturnType<typeof readAssayDraft>> & { file: File };

export function AssayWorkbench({
  lotId, busy, run,
}: {
  lotId: string;
  busy: boolean;
  run: (path: string, init?: RequestInit) => Promise<unknown>;
}) {
  const [draft, setDraft] = useState<Draft | null>(null);
  const [manualMode, setManualMode] = useState(true);
  const [page, setPage] = useState(1);
  const [selected, setSelected] = useState<number | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [previewReady, setPreviewReady] = useState(false);
  const [working, setWorking] = useState(false);
  const [signed, setSigned] = useState(false);
  const [message, setMessage] = useState("");
  const markPreviewReady = useCallback(() => setPreviewReady(true), []);

  function resetDraft() {
    setDraft(null);
    setPage(1);
    setSelected(null);
    setConfirmed(false);
    setPreviewReady(false);
    setSigned(false);
    setMessage("");
  }

  async function parse(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!lotId || busy || working) return;
    resetDraft();
    const form = new FormData(event.currentTarget);
    const file = form.get("file");
    form.delete("assay_mode");
    if (!(file instanceof File) || !file.size || file.size > MAX_PDF_BYTES) {
      setMessage("50 MiB хүртэлх PDF файл сонгоно уу.");
      return;
    }
    setWorking(true);
    try {
      const result = await run(`lots/${lotId}/assay-parse?manual=${manualMode}`, { method: "POST", body: form });
      if (!result) return;
      const parsed = readAssayDraft(result);
      if (!parsed) {
        setMessage("Хянах талбар олдсонгүй. Эх PDF-ээ шалгаад дахин уншуулна уу.");
        return;
      }
      const actualHash = toHex(await sha256(new Uint8Array(await file.arrayBuffer())));
      if (actualHash !== parsed.pdfHash) {
        setMessage("PDF файлын хэш серверийн хариутай таарахгүй байна. Дахин уншуулна уу.");
        return;
      }
      const firstCitation = parsed.fields.findIndex((field) => field.box_2d !== null);
      if (firstCitation >= 0) {
        setSelected(firstCitation);
        setPage(parsed.fields[firstCitation].page_number);
      }
      setDraft({ ...parsed, file });
    } catch {
      setMessage("PDF-ийг нээж шалгаж чадсангүй. Дахин оролдоно уу.");
    } finally {
      setWorking(false);
    }
  }

  function selectField(index: number) {
    if (!draft) return;
    setSelected(index);
    setPage(draft.fields[index].page_number);
  }

  function changeField(index: number, property: "value" | "unit", value: string) {
    setDraft((current) => current && ({
      ...current,
      fields: current.fields.map((field, i) => i === index ? editAssayField(field, property, value) : field),
    }));
    setConfirmed(false);
  }

  async function sign(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!draft || !previewReady || !confirmed || busy || working || signed) return;
    setMessage("");
    if (draft.manual && !manualAssayReady(draft.fields))
      return setMessage("Дээж, тайлангийн дугаар болон зэсийн хувийг шалгана уу.");
    setWorking(true);
    try {
      const approved = approvedAssay(draft.fields);
      const approvedHash = toHex(await sha256(canonicalBytes(approved)));
      const labSig = await signPayload({
        event: "ASSAY_SIGNED",
        lot_id: lotId,
        draft_id: draft.id,
        lab_pdf_sha256: draft.pdfHash,
        approved_json_sha256: approvedHash,
        ...approved,
      });
      const result = await run(`lots/${lotId}/assay-sign`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          draft_id: draft.id,
          approved_json_sha256: approvedHash,
          approved_fields: approved.extracted_fields,
          box_2d: approved.box_2d,
          lab_sig: labSig,
        }),
      });
      if (result) setSigned(true);
    } catch (error) {
      setMessage(error instanceof Error && error.message === "SIGNING_KEY_NOT_INITIALIZED"
        ? "Эхлээд гарын үсгийн түлхүүрээ тохируулна уу."
        : "Гарын үсэг үүсгэж чадсангүй. Дахин оролдоно уу.");
    } finally {
      setWorking(false);
    }
  }

  return (
    <section className="data-card assay-review" aria-labelledby="assay-title">
      <h2 id="assay-title">Лабораторийн PDF хянах</h2>
      <form className="assay-upload" onSubmit={parse}>
        <div className="field">
          <label htmlFor="assay-file">Шинжилгээний PDF · 50 MiB хүртэл</label>
          <input id="assay-file" name="file" type="file" accept="application/pdf,.pdf" onChange={resetDraft} disabled={busy || working} required />
        </div>
        <div className="field">
          <label htmlFor="assay-mode">Өгөгдөл оруулах арга</label>
          <select id="assay-mode" name="assay_mode" value={manualMode ? "manual" : "ai"}
            disabled={busy || working} onChange={(event) => {
              setManualMode(event.target.value === "manual"); resetDraft();
            }}>
            <option value="manual">Гараар бөглөх, AI ашиглахгүй</option>
            <option value="ai">Gemini-ээр талбар уншуулах</option>
          </select>
        </div>
        {!manualMode && <p className="muted">AI горимд PDF нь Gemini үйлчилгээ рүү дамжина.</p>}
        <button className="button primary" disabled={!lotId || busy || working}>
          {manualMode ? "PDF шалгаж ноорог нээх" : "Талбаруудыг уншуулах"}
        </button>
      </form>
      {message && <p className="banner warning" role="alert">{message}</p>}
      {draft && (
        <div className="assay-review-grid">
          <AssayPdfPreview
            file={draft.file} page={page} selected={selected} fields={draft.fields}
            onSelect={(index) => {
              selectField(index);
              document.getElementById(`assay-label-${index}`)?.focus();
            }}
            onPage={(next) => { setPage(next); setSelected(null); }}
            onRendered={markPreviewReady}
          />
          <form className="assay-fields" onSubmit={sign}>
            <h3>{draft.manual ? "PDF-ээс харж бөглөх" : "Олдсон талбарууд"}</h3>
            <div className="assay-field-list">
              {draft.fields.map((field, index) => (
                <fieldset className="assay-field" data-selected={selected === index} key={index}>
                  <legend>
                    <button id={`assay-label-${index}`} type="button" onClick={() => selectField(index)} aria-pressed={selected === index}>
                      {field.label} <small>· {field.page_number}-р хуудас</small>
                    </button>
                  </legend>
                  <p className={field.status === "AMBER_WARNING" ? "assay-warning" : "assay-field-note"}>
                    {field.status === "USER_CONFIRMED" ? "Аудитор зассан" :
                      field.status === "AMBER_WARNING" ? (field.warning_reason || "Нягталж шалгана уу") :
                      field.box_2d ? "PDF дээр тэмдэглэгдсэн" : "Байршил тодорхойгүй"}
                  </p>
                  <div className="assay-values">
                    <div className="field">
                      <label htmlFor={`assay-value-${index}`}>Утга</label>
                      <input id={`assay-value-${index}`} value={field.value ?? ""} maxLength={draft.manual ? 80 : 500} disabled={busy || working || signed} onChange={(event) => changeField(index, "value", event.target.value)} />
                    </div>
                    <div className="field">
                      <label htmlFor={`assay-unit-${index}`}>Нэгж</label>
                      <input id={`assay-unit-${index}`} value={field.unit ?? ""} maxLength={50} disabled={draft.manual || busy || working || signed} onChange={(event) => changeField(index, "unit", event.target.value)} />
                    </div>
                  </div>
                </fieldset>
              ))}
            </div>
            <label className="assay-confirm">
              <input type="checkbox" checked={confirmed} onChange={(event) => setConfirmed(event.target.checked)} disabled={!previewReady || busy || working || signed} required />
              Талбаруудыг PDF-тэй тулгаж шалгасан
            </label>
            <button className="button primary" disabled={!previewReady || !confirmed || busy || working || signed}>
              {signed ? "Гарын үсэг зурсан" : "Гарын үсэг зурж батлах"}
            </button>
            <details>
              <summary>PDF-ийн SHA-256</summary>
              <code className="mono">{draft.pdfHash}</code>
            </details>
          </form>
        </div>
      )}
    </section>
  );
}
