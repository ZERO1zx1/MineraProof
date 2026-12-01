"use client";

import { ChangeEvent, FormEvent, useEffect, useRef, useState } from "react";
import { classifyPdf, type PdfRegistry } from "@/lib/pdf-commitment";

type Classified = ReturnType<typeof classifyPdf>;
type Result =
  | { state: "IDLE" | "HASHING" }
  | { state: "ERROR"; code: string }
  | (Classified & { lot: string; hash: string });
type WorkerReply = { ok: boolean; hash?: string; code?: string };

export function PdfVerifier({ initialLot = "" }: { initialLot?: string }) {
  const worker = useRef<Worker | null>(null);
  const request = useRef<AbortController | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const [lotCode, setLotCode] = useState(initialLot);
  const [result, setResult] = useState<Result>({ state: "IDLE" });

  function clearPending() {
    request.current?.abort();
    worker.current?.terminate();
    worker.current = null;
  }

  useEffect(() => () => {
    request.current?.abort();
    worker.current?.terminate();
  }, []);

  function verify(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    clearPending();
    const code = lotCode.trim().toUpperCase().normalize("NFC");
    if (!/^(?:MN-[A-Z]{2}-\d{4}-\d{4}|MV-\d{4,})$/.test(code))
      return setResult({ state: "ERROR", code: "Ачилтын дугаараа шалгана уу." });
    const file = fileInput.current?.files?.[0];
    if (!file) return setResult({ state: "ERROR", code: "PDF файл сонгоно уу." });
    if (!window.isSecureContext || !crypto.subtle)
      return setResult({ state: "ERROR", code: "HTTPS холболтоор нээнэ үү." });
    const controller = new AbortController();
    request.current = controller;
    try {
      const job = new Worker("/pdf-hash-worker.js");
      worker.current = job;
      setResult({ state: "HASHING" });
      job.onerror = () => {
        job.terminate();
        if (!controller.signal.aborted)
          setResult({ state: "ERROR", code: "Файлыг уншиж чадсангүй." });
      };
      job.onmessage = async ({ data }: MessageEvent<WorkerReply>) => {
        job.terminate();
        if (controller.signal.aborted) return;
        if (!data.ok || !data.hash)
          return setResult({ state: "ERROR", code: "Файл зөв бүтэцтэй PDF биш эсвэл хэт том байна." });
        try {
          // Only the lot code leaves the browser, never the file or its hash.
          const response = await fetch(
            "/api/public/passport/" + encodeURIComponent(code) + "/pdf-revisions",
            { cache: "no-store", signal: AbortSignal.any([controller.signal, AbortSignal.timeout(12_000)]) },
          );
          if (!response.ok) throw new Error("REGISTRY_LOOKUP_FAILED");
          const registry = await response.json() as PdfRegistry;
          if (!controller.signal.aborted)
            setResult({ ...classifyPdf(data.hash, registry), lot: registry.lotCode, hash: data.hash });
        } catch {
          if (!controller.signal.aborted)
            setResult({ state: "ERROR", code: "Ачилтын бүртгэлийг уншиж чадсангүй. Дугаар, холболтоо шалгана уу." });
        }
      };
      job.postMessage(file);
    } catch {
      if (!controller.signal.aborted)
        setResult({ state: "ERROR", code: "Энэ хөтөч дээр PDF шалгагч эхэлсэнгүй." });
    }
  }

  function changeLot(event: ChangeEvent<HTMLInputElement>) {
    clearPending();
    setLotCode(event.target.value);
    setResult({ state: "IDLE" });
  }

  return (
    <div className="panel form-stack">
      <form className="form-stack" onSubmit={verify}>
        <div className="field">
          <label htmlFor="verify-lot">Ачилтын дугаар / MV лиценз</label>
          <input id="verify-lot" className="mono" value={lotCode} onChange={changeLot}
            placeholder="MN-CU-2026-0001" required />
        </div>
        <div className="field">
          <label htmlFor="pdf-file">Шалгах PDF</label>
          <input id="pdf-file" type="file" accept="application/pdf,.pdf" ref={fileInput}
            onChange={() => { clearPending(); setResult({ state: "IDLE" }); }} required />
        </div>
        <button className="button primary" disabled={result.state === "HASHING"}>Тайлан шалгах</button>
      </form>
      <ResultBanner result={result} />
      <p className="form-help">Файл болон хэш нь утас эсвэл компьютерээс чинь гарахгүй. Зөвхөн ачилтын бүртгэл татна. Энэ шалгалт шинжилгээний дүн үнэн эсэхийг батлахгүй.</p>
    </div>
  );
}

function ResultBanner({ result }: { result: Result }) {
  if (result.state === "IDLE") return null;
  if (result.state === "HASHING") return <p className="banner" role="status">PDF шалгаж байна…</p>;
  if (result.state === "ERROR") return <p className="banner danger" role="status">{result.code}</p>;
  if (!("hash" in result)) return null;
  const labels = {
    VERIFIED: "Таарсан, хүчинтэй",
    SUPERSEDED: "Шинэ хувилбараар солигдсон",
    VOID: "Хүчингүй болгосон",
    NOT_CURRENT: "Таарсан ч одоогоор хүчинтэй биш",
    UNKNOWN: "Тулгах бүртгэл хүрэлцэхгүй",
    TAMPERED: "Бүртгэлтэй PDF-тэй таарахгүй",
  };
  const style = result.state === "VERIFIED" ? "success" : result.state === "TAMPERED" ? "danger" : "warning";
  return (
    <div className={`banner ${style}`} role="status">
      <strong>{labels[result.state]}</strong>
      <p>{result.lot}{"revision" in result ? ` · Rev.${result.revision}` : ""}</p>
      <details>
        <summary>Файлын SHA-256</summary>
        <p className="mono" style={{ overflowWrap: "anywhere" }}>{result.hash}</p>
      </details>
    </div>
  );
}
