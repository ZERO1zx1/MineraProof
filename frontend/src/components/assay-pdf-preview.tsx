"use client";

import { useEffect, useRef, useState } from "react";
import type { PDFDocumentLoadingTask, PDFDocumentProxy, RenderTask } from "pdfjs-dist";
import { assayBoxStyle, type AssayField } from "@/lib/assay-review";

type Props = {
  file: File;
  page: number;
  fields: AssayField[];
  selected: number | null;
  onSelect: (index: number) => void;
  onPage: (page: number) => void;
  onRendered: () => void;
};

export function AssayPdfPreview({ file, page, fields, selected, onSelect, onPage, onRendered }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [document, setDocument] = useState<PDFDocumentProxy | null>(null);
  const [renderedPage, setRenderedPage] = useState(0);
  const [error, setError] = useState("");
  const visible = !error && renderedPage === page;

  useEffect(() => {
    let active = true;
    let loading: PDFDocumentLoadingTask | undefined;
    async function open() {
      const pdfjs = await import("pdfjs-dist");
      const data = new Uint8Array(await file.arrayBuffer());
      if (!active) return;
      const assets = `/pdfjs/${pdfjs.version}/`;
      pdfjs.GlobalWorkerOptions.workerSrc = assets + "pdf.worker.min.mjs";
      loading = pdfjs.getDocument({
        data,
        cMapUrl: assets + "cmaps/",
        cMapPacked: true,
        standardFontDataUrl: assets + "standard_fonts/",
        iccUrl: assets + "iccs/",
        wasmUrl: assets + "wasm/",
        useWasm: false,
        enableXfa: false,
        disableWorkerRendering: true,
      });
      const loaded = await loading.promise;
      if (active) setDocument(loaded);
    }
    void open().catch(() => {
      if (active) setError("PDF нээгдсэнгүй. Эх файлаа шалгаад дахин сонгоно уу.");
    });
    return () => {
      active = false;
      void loading?.destroy().catch(() => undefined);
    };
  }, [file]);

  useEffect(() => {
    const target = canvas.current;
    const source = document;
    if (!source || !target || page > source.numPages) return;
    let active = true;
    let rendering: RenderTask | undefined;
    async function render() {
      const current = await source!.getPage(page);
      if (!active) return;
      const viewportAtOne = current.getViewport({ scale: 1 });
      const scale = Math.min(1600 / Math.max(viewportAtOne.width, viewportAtOne.height), 3);
      const viewport = current.getViewport({ scale });
      const pageCanvas = window.document.createElement("canvas");
      pageCanvas.width = Math.ceil(viewport.width);
      pageCanvas.height = Math.ceil(viewport.height);
      rendering = current.render({ canvas: pageCanvas, viewport });
      await rendering.promise;
      if (!active || !target) return;
      target.width = pageCanvas.width;
      target.height = pageCanvas.height;
      target.getContext("2d")?.drawImage(pageCanvas, 0, 0);
      setError("");
      setRenderedPage(page);
      onRendered();
    }
    void render().catch(() => {
      if (active) setError("Энэ хуудсыг харуулж чадсангүй. Өөр хуудас сонгоод үзнэ үү.");
    });
    return () => {
      active = false;
      rendering?.cancel();
    };
  }, [document, page, onRendered]);

  return (
    <div className="assay-viewer">
      <nav className="assay-page-nav" aria-label="PDF хуудас">
        <button className="button secondary" type="button" disabled={!document || page <= 1} onClick={() => onPage(Math.min(page - 1, document?.numPages ?? 1))}>Өмнөх</button>
        <span className="mono" aria-live="polite">
          {document ? `${page} / ${document.numPages}` : "PDF"}
        </span>
        <button className="button secondary" type="button" disabled={!document || page >= document.numPages} onClick={() => onPage(page + 1)}>Дараах</button>
      </nav>
      {error && <p role="alert">{error}</p>}
      {!error && !visible && <p role="status">{document && page > document.numPages ? "Тэмдэглэгээний хуудас энэ PDF-д байхгүй." : "Хуудсыг ачаалж байна…"}</p>}
      <div className="assay-paper" hidden={!visible}>
        <canvas ref={canvas} aria-label={`PDF-ийн ${page}-р хуудас`} />
        {visible && fields.map((field, index) =>
          field.page_number === page && field.box_2d ? (
            <button
              className="assay-box"
              type="button"
              key={index}
              style={assayBoxStyle(field.box_2d)}
              aria-label={`${field.label} талбарыг сонгох`}
              aria-pressed={selected === index}
              title={field.label}
              onClick={() => onSelect(index)}
            />
          ) : null,
        )}
      </div>
    </div>
  );
}
