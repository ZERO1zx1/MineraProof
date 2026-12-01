"use client";

import { ChangeEvent, FormEvent, useEffect, useRef, useState } from "react";
import { passportCode } from "@/lib/passport-code";
import { classifyPdf, type PdfRegistry } from "@/lib/pdf-commitment";

type Classified = ReturnType<typeof classifyPdf>;
type Result =
  | { state: "IDLE" | "HASHING" }
  | { state: "ERROR"; code: string }
  | { state: "REGISTRY_UNAVAILABLE"; code: string; localHash: string }
  | (Classified & { lot: string; hash: string });
type WorkerReply = { ok: boolean; hash?: string; code?: string };

const demoCases = [
  { label: "Шинэ тайлан", sample: "current", lot: "MN-CU-2026-0001" },
  { label: "Өмнөх тайлан", sample: "original", lot: "MN-CU-2026-0001" },
  { label: "Таарахгүй файл", sample: "mismatch", lot: "MN-CU-2026-0001" },
  { label: "Хүчингүй тайлан", sample: "current", lot: "MN-CU-2026-0002" },
] as const;

export function PdfVerifier({ initialLot = "", allowDemo = false }: { initialLot?: string; allowDemo?: boolean }) {
  const worker = useRef<Worker | null>(null);
  const request = useRef<AbortController | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const [lotCode, setLotCode] = useState(initialLot);
  const [result, setResult] = useState<Result>({ state: "IDLE" });

  function clearPending() {
    request.current?.abort();
    request.current = null;
    worker.current?.terminate();
    worker.current = null;
  }

  useEffect(() => () => {
    request.current?.abort();
    worker.current?.terminate();
  }, []);

  useEffect(() => {
    const invalidate = () => setResult((previous) => "hash" in previous
      ? { state: "REGISTRY_UNAVAILABLE", code: "Холболт тасарсан. Холбогдоод тайланг дахин шалгана уу.", localHash: previous.hash }
      : previous);
    window.addEventListener("offline", invalidate);
    return () => window.removeEventListener("offline", invalidate);
  }, []);

  function verify(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    clearPending();
    const code = passportCode(lotCode);
    if (!code)
      return setResult({ state: "ERROR", code: "Ачилтын дугаараа шалгана уу." });
    const file = fileInput.current?.files?.[0];
    if (!file) return setResult({ state: "ERROR", code: "PDF файл сонгоно уу." });
    const controller = new AbortController();
    request.current = controller;
    checkFile(file, code, controller);
  }

  function checkFile(file: File, code: string, controller: AbortController) {
    if (!window.isSecureContext || !globalThis.crypto?.subtle)
      return setResult({ state: "ERROR", code: "HTTPS холболтоор нээнэ үү." });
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
          if (!response.ok) throw new Error(response.status === 404 ? "LOT_NOT_FOUND" : "REGISTRY_UNAVAILABLE");
          const registry = await response.json() as PdfRegistry;
          if (!controller.signal.aborted)
            setResult({ ...classifyPdf(data.hash, registry), lot: registry.lotCode, hash: data.hash });
        } catch (cause) {
          if (controller.signal.aborted) return;
          if (cause instanceof Error && cause.message === "LOT_NOT_FOUND") {
            setResult({ state: "REGISTRY_UNAVAILABLE", code: "Ачилт олдсонгүй. Дугаараа шалгана уу.", localHash: data.hash });
          } else {
            setResult({ state: "REGISTRY_UNAVAILABLE", code: "Ачилтын бүртгэлтэй холбогдсонгүй. Холбогдсоны дараа дахин шалгана уу.", localHash: data.hash });
          }
        }
      };
      job.postMessage(file);
    } catch {
      if (!controller.signal.aborted)
        setResult({ state: "ERROR", code: "Энэ хөтөч дээр PDF шалгагч эхэлсэнгүй." });
    }
  }

  async function verifyDemo(demo: typeof demoCases[number]) {
    clearPending();
    if (fileInput.current) fileInput.current.value = "";
    setLotCode(demo.lot);
    setResult({ state: "HASHING" });
    const controller = new AbortController();
    request.current = controller;
    try {
      const response = await fetch(`/api/demo/reports/${demo.sample}`, {
        signal: AbortSignal.any([controller.signal, AbortSignal.timeout(5000)]),
        cache: "no-store",
      });
      if (!response.ok) throw new Error("DEMO_UNAVAILABLE");
      const file = new File([await response.blob()], `demo-${demo.sample}.pdf`, { type: "application/pdf" });
      if (!controller.signal.aborted) checkFile(file, demo.lot, controller);
    } catch {
      if (!controller.signal.aborted)
        setResult({ state: "ERROR", code: "Жишээ файлыг татаж чадсангүй. Демо API-г шалгана уу." });
    }
  }

  function changeLot(event: ChangeEvent<HTMLInputElement>) {
    clearPending();
    setLotCode(event.target.value);
    setResult({ state: "IDLE" });
  }

  return (
    <div className="panel form-stack">
      {allowDemo && (
        <section className="demo-picker" aria-labelledby="demo-cases">
          <span className="eyebrow">ЗОХИОМОЛ ӨГӨГДӨЛ</span>
          <h2 id="demo-cases">Дөрвөн жишээ</h2>
          <p className="form-help">Товч дарахад жишээ PDF-ийг бодит шалгагчаар шалгана. Хүлээх зуур өөр жишээ сонгож болно.</p>
          <div className="demo-buttons">
            {demoCases.map((demo) => (
              <button type="button" className="button secondary" key={demo.label} onClick={() => void verifyDemo(demo)}>
                {demo.label}
              </button>
            ))}
          </div>
        </section>
      )}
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
      <p className="form-help">Өөрийн PDF болон түүний хэшийг сервер рүү илгээхгүй. Зөвхөн ачилтын бүртгэл татна. Энэ шалгалт шинжилгээний дүн үнэн эсэхийг батлахгүй.</p>
    </div>
  );
}

function ResultBanner({ result }: { result: Result }) {
  if (result.state === "IDLE") return null;
  if (result.state === "HASHING") return <p className="banner" role="status">PDF шалгаж байна…</p>;
  if (result.state === "ERROR") return <p className="banner danger" role="status">{result.code}</p>;
  if (result.state === "REGISTRY_UNAVAILABLE") return (
    <div className="banner warning" role="status">
      <strong>Зөвхөн файлын SHA-256 тооцсон. Тайлангийн хүчинтэй эсэх тодорхойгүй.</strong>
      <p>{result.code}</p>
      <p className="mono" style={{ overflowWrap: "anywhere" }}>{result.localHash}</p>
    </div>
  );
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
