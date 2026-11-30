"use client";

import { ChangeEvent, FormEvent, useEffect, useRef, useState } from "react";

type Result = {
  state: "IDLE" | "HASHING" | "VERIFIED" | "TAMPERED" | "VOIDED" | "ERROR";
  hash?: string;
  code?: string;
  name?: string;
  size?: number;
};

export function PdfVerifier() {
  const worker = useRef<Worker | null>(null);
  const [lotCode, setLotCode] = useState("");
  const [registry, setRegistry] = useState<{
    expected: string;
    status: string;
  } | null>(null);
  const [result, setResult] = useState<Result>({ state: "IDLE" });

  useEffect(() => {
    worker.current = new Worker("/pdf-hash-worker.js");
    worker.current.onmessage = (
      event: MessageEvent<{
        ok: boolean;
        hash?: string;
        code?: string;
        name?: string;
        size?: number;
      }>,
    ) => {
      const message = event.data;
      if (!message.ok || !message.hash)
        return setResult({ state: "ERROR", code: message.code });
      if (!registry)
        return setResult({
          state: "ERROR",
          code: "REGISTRY_COMMITMENT_REQUIRED",
        });
      const state =
        message.hash !== registry.expected
          ? "TAMPERED"
          : registry.status === "VOIDED"
            ? "VOIDED"
            : registry.status === "ANCHORED_EFFECTIVE"
              ? "VERIFIED"
              : "ERROR";
      if (state === "ERROR")
        return setResult({
          state,
          hash: message.hash,
          code: `REVISION_${registry.status}`,
        });
      setResult({
        state,
        hash: message.hash,
        name: message.name,
        size: message.size,
      });
    };
    return () => worker.current?.terminate();
  }, [registry]);

  async function loadRegistry(event: FormEvent) {
    event.preventDefault();
    const code = lotCode.trim().toUpperCase().normalize("NFC");
    if (!/^MN-[A-Z]{2}-\d{4}-\d{4}$/.test(code) && !/^MV-\d{4,}$/.test(code)) {
      return setResult({ state: "ERROR", code: "INVALID_LOT_CODE" });
    }
    const response = await fetch(
      `/api/public/passport/${encodeURIComponent(code)}`,
      { cache: "no-store", headers: { accept: "application/json" } },
    ).catch(() => null);
    if (!response?.ok)
      return setResult({ state: "ERROR", code: "REGISTRY_LOOKUP_FAILED" });
    const passport = (await response.json()) as {
      labPdfSha256?: string | null;
      status?: string;
    };
    if (
      !passport.labPdfSha256 ||
      !/^[0-9a-f]{64}$/.test(passport.labPdfSha256)
    ) {
      return setResult({ state: "ERROR", code: "LAB_PDF_COMMITMENT_MISSING" });
    }
    setRegistry({
      expected: passport.labPdfSha256,
      status: passport.status || "UNKNOWN",
    });
    setResult({ state: "IDLE" });
  }

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    if (!window.isSecureContext || !crypto.subtle)
      return setResult({ state: "ERROR", code: "SECURE_CONTEXT_REQUIRED" });
    setResult({ state: "HASHING", name: file.name, size: file.size });
    worker.current?.postMessage(file);
  }

  return (
    <div className="panel form-stack">
      <form className="form-stack" onSubmit={loadRegistry}>
        <div className="field">
          <label htmlFor="verify-lot">Registry lot / MV code</label>
          <input
            id="verify-lot"
            className="mono"
            value={lotCode}
            onChange={(e) => {
              setLotCode(e.target.value);
              setRegistry(null);
            }}
            placeholder="MN-CU-2026-0001"
            required
          />
        </div>
        <button className="button secondary">Registry commitment татах</button>
      </form>
      {registry && (
        <div className="banner">
          <strong>Registry · {registry.status}</strong>
          <p className="mono">{registry.expected}</p>
        </div>
      )}
      <div className="field">
        <label htmlFor="pdf-file">PDF файл</label>
        <input
          id="pdf-file"
          type="file"
          accept="application/pdf,.pdf"
          onChange={selectFile}
          disabled={!registry}
        />
      </div>
      <ResultBanner result={result} />
      <p className="form-help">
        Файл browser-оос гарахгүй. Web Worker exact raw bytes SHA-256-г
        production registry-ийн commitment/status-тэй харьцуулна.
      </p>
    </div>
  );
}

function ResultBanner({ result }: { result: Result }) {
  if (result.state === "IDLE") return null;
  if (result.state === "HASHING")
    return <div className="banner">⌛ Local SHA-256 тооцоолж байна…</div>;
  if (result.state === "ERROR")
    return (
      <div className="banner danger">
        ✕ {result.code}
        {result.hash && <p className="mono">{result.hash}</p>}
      </div>
    );
  const style =
    result.state === "VERIFIED"
      ? "success"
      : result.state === "VOIDED"
        ? "warning"
        : "danger";
  const label =
    result.state === "VERIFIED"
      ? "✓ VERIFIED"
      : result.state === "VOIDED"
        ? "⊘ VOIDED — SUPERSEDED"
        : "✕ TAMPERED";
  return (
    <div className={`banner ${style}`}>
      <strong>{label}</strong>
      <p className="mono">{result.hash}</p>
      <small>
        {result.name} · {result.size?.toLocaleString()} bytes
      </small>
    </div>
  );
}
