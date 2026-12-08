import { useEffect, useRef, useState } from 'react';
import type { DragEvent } from 'react';
import { ArrowRight, CircleAlert, FileCheck2, FileScan, FileUp, Fingerprint, FlaskConical, LockKeyhole, ShieldCheck, ShieldX, Undo2 } from 'lucide-react';
import { Link } from 'react-router-dom';
import { ApiError, api } from '../api';
import { useLanguage } from '../i18n';
import { verifierCopy } from './copy';
import { changeOneByte, PdfValidationError, readPdf } from './pdf_guard';
import { makeSamplePdf, pdfSamples } from './samples';
import { sha256 } from './sha256';
import { canApproveExport, effectivePdfStatus, pdfVerdictSchema } from './verdict';
import type { PdfVerdict } from './verdict';
import './verifier.css';

type Document = {
  name: string;
  bytes: Uint8Array<ArrayBuffer>;
  digest: string;
  sample?: (typeof pdfSamples)[number];
};

type Registry = { kind: 'lookup' | 'unavailable' | 'loginRequired' } | { kind: 'ready'; verdict: PdfVerdict };
type Mutation = { digest: string; offset: number };

function HexDigest({ value, compare }: { value: string; compare?: string }) {
  return (
    <code className="pdf-hex mono" aria-label={value}>
      {value.match(/.{8}/g)?.map((group, groupIndex) => (
        <span className="pdf-hex-group" key={groupIndex} aria-hidden="true">
          {[...group].map((character, index) => (
            <span className={compare && character !== compare[groupIndex * 8 + index] ? 'pdf-hex-difference' : undefined} key={index}>{character}</span>
          ))}
        </span>
      ))}
    </code>
  );
}

export function PdfVerifier() {
  const { lang } = useLanguage();
  const copy = verifierCopy[lang];
  const input = useRef<HTMLInputElement>(null);
  const request = useRef<AbortController | null>(null);
  const dragDepth = useRef(0);
  const [dragging, setDragging] = useState(false);
  const [processing, setProcessing] = useState(false);
  const [document, setDocument] = useState<Document>();
  const [registry, setRegistry] = useState<Registry>();
  const [mutation, setMutation] = useState<Mutation>();
  const [mutating, setMutating] = useState(false);
  const [error, setError] = useState<'invalid' | 'localError'>();

  useEffect(() => () => request.current?.abort(), []);

  function beginDocument() {
    request.current?.abort();
    const operation = new AbortController();
    request.current = operation;
    setDocument(undefined);
    setRegistry(undefined);
    setMutation(undefined);
    setMutating(false);
    setError(undefined);
    setProcessing(true);
    return operation.signal;
  }

  async function lookup(digest: string, signal: AbortSignal) {
    setRegistry({ kind: 'lookup' });
    try {
      const verdict = await api('/api/v1/verify/pdf-hash', {
        method: 'POST', json: { pdfSha256: digest }, schema: pdfVerdictSchema, auth: false, signal,
      });
      if (verdict.pdfSha256 !== digest) throw new Error('Registry digest mismatch');
      if (!signal.aborted) setRegistry({ kind: 'ready', verdict });
    } catch (cause) {
      if (!signal.aborted) {
        const kind = cause instanceof ApiError && cause.status === 401 ? 'loginRequired' : 'unavailable';
        setRegistry({ kind });
      }
    }
  }

  async function inspect(file: File | (typeof pdfSamples)[number]) {
    const signal = beginDocument();
    try {
      if (file instanceof File) {
        const bytes = await readPdf(file);
        if (signal.aborted) return;
        const digest = await sha256(bytes);
        if (signal.aborted) return;
        setDocument({ bytes, digest, name: file.name });
        void lookup(digest, signal);
      } else {
        const bytes = makeSamplePdf(file);
        const digest = await sha256(bytes);
        if (signal.aborted) return;
        setDocument({ bytes, digest, name: file.fileName, sample: file });
        setRegistry({ kind: 'ready', verdict: { status: file.status, pdfSha256: digest, lotCode: file.lotCode, revNo: file.revNo } });
      }
    } catch (cause) {
      if (!signal.aborted) setError(cause instanceof PdfValidationError ? 'invalid' : 'localError');
    } finally {
      if (!signal.aborted) setProcessing(false);
    }
  }

  async function tamper() {
    if (!document || mutating) return;
    if (mutation) {
      setMutation(undefined);
      return;
    }
    const signal = request.current?.signal;
    setMutating(true);
    setError(undefined);
    try {
      const changed = changeOneByte(document.bytes);
      const digest = await sha256(changed.bytes);
      if (!signal?.aborted) setMutation({ digest, offset: changed.offset });
    } catch {
      if (!signal?.aborted) setError('localError');
    } finally {
      if (!signal?.aborted) setMutating(false);
    }
  }

  function onDrop(event: DragEvent<HTMLDivElement>) {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    dragDepth.current = 0;
    setDragging(false);
    const file = event.dataTransfer.files[0];
    if (file) void inspect(file);
  }

  const verdict = registry?.kind === 'ready' ? registry.verdict : undefined;
  const status = document ? effectivePdfStatus(verdict?.status, document.digest, mutation?.digest ?? document.digest) : undefined;
  const gateLocked = !status || !canApproveExport(status) || mutating;
  const exportPath = verdict?.lotCode && !document?.sample ? `/portal/export-gate?lot=${encodeURIComponent(verdict.lotCode)}` : '/portal/export-gate';
  const notes = {
    VERIFIED: copy.verified,
    SUPERSEDED: copy.superseded,
    VOIDED: copy.voided,
    TAMPERED: mutation ? copy.changed : copy.tampered,
  };

  return (
    <div className="pdf-verifier" aria-label={copy.fileLabel}>
      <div className="pdf-controls">
        <div
          className={`pdf-dropzone${dragging ? ' is-dragging' : ''}`}
          onDragEnter={(event) => {
            if (!event.dataTransfer.types.includes('Files')) return;
            event.preventDefault();
            dragDepth.current++;
            setDragging(true);
          }}
          onDragOver={(event) => {
            if (event.dataTransfer.types.includes('Files')) event.preventDefault();
          }}
          onDragLeave={() => {
            dragDepth.current = Math.max(0, dragDepth.current - 1);
            if (!dragDepth.current) setDragging(false);
          }}
          onDrop={onDrop}
        >
          <FileUp className="pdf-upload-icon" size={24} aria-hidden="true" />
          <input
            ref={input}
            type="file"
            hidden
            accept=".pdf,application/pdf"
            onChange={(event) => {
              const file = event.currentTarget.files?.[0];
              event.currentTarget.value = '';
              if (file) void inspect(file);
            }}
          />
          <button className="button button-secondary" type="button" onClick={() => input.current?.click()}>{copy.select}</button>
          <span>{copy.drag}</span>
        </div>
        <div className="pdf-samples" aria-label={copy.sampleLabel} role="group">
          <p>{copy.sampleLabel}</p>
          <div className="pdf-sample-list">
            {pdfSamples.map((sample) => (
              <button type="button" key={sample.status} aria-pressed={document?.sample === sample} onClick={() => void inspect(sample)}>
                <span className={`pdf-sample-marker ${sample.status.toLowerCase()}`} aria-hidden="true" />
                {sample.label[lang]}
              </button>
            ))}
          </div>
        </div>
        <p className="pdf-privacy"><LockKeyhole size={14} aria-hidden="true" />{copy.privacy}</p>
      </div>

      <div className="pdf-output">
        <div className="pdf-output-header">
          <span><Fingerprint size={17} aria-hidden="true" />{copy.outputLabel}</span>
          <span className="pdf-algorithm mono">SHA-256</span>
        </div>
        <div className="pdf-output-body">
          <div className="pdf-output-status" role="status">
            {!document && (
              <div className={`pdf-idle${error ? ' pdf-error' : ''}`}>
                {error ? <CircleAlert size={22} aria-hidden="true" /> : <FileScan size={22} aria-hidden="true" />}
                <p>{error ? copy[error] : processing ? copy.hashing : copy.idle}</p>
              </div>
            )}
            {document && (
              <>
                <div className="pdf-output-file">
                  <FileCheck2 size={16} aria-hidden="true" />
                  <span className="mono">{document.name}</span>
                  {document.sample && <small>{copy.sample}</small>}
                </div>
                {status && (
                  <div className={`pdf-verdict ${status.toLowerCase()}`}>
                    {status === 'VERIFIED' ? <ShieldCheck size={19} aria-hidden="true" /> : <ShieldX size={19} aria-hidden="true" />}
                    <div>
                      <strong className="mono">{status}</strong>
                      <p>{notes[status]}</p>
                    </div>
                  </div>
                )}
                {!status && registry && registry.kind !== 'ready' && <p className="pdf-registry-state">{copy[registry.kind]}</p>}
                {error && <p className="pdf-error">{copy[error]}</p>}
                {verdict?.lotCode && !mutation && (
                  <p className="pdf-lot mono">{verdict.lotCode}{verdict.revNo != null && ` / Rev.${verdict.revNo}`}</p>
                )}
              </>
            )}
          </div>
          {document && (
            <div className="pdf-digests">
              <div className="pdf-digest">
                <span>{mutation ? copy.original : copy.localDigest}</span>
                <HexDigest value={document.digest} />
              </div>
              {mutation && (
                <div className="pdf-digest">
                  <span>{copy.modified} · {copy.byte} <b className="mono">{mutation.offset}</b></span>
                  <HexDigest value={mutation.digest} compare={document.digest} />
                </div>
              )}
            </div>
          )}
          {document && registry?.kind === 'unavailable' && (
            <button className="pdf-retry" type="button" onClick={() => {
              const signal = request.current?.signal;
              if (signal && !signal.aborted) void lookup(document.digest, signal);
            }}>{copy.retry}</button>
          )}
        </div>
        <div className="pdf-output-actions">
          <button className="button button-secondary" type="button" disabled={!document || mutating} onClick={() => void tamper()}>
            {mutation ? <Undo2 size={16} aria-hidden="true" /> : <FlaskConical size={16} aria-hidden="true" />}
            {mutating ? copy.tampering : mutation ? copy.reset : copy.tamper}
          </button>
          {gateLocked ? (
            <button className="button button-secondary pdf-gate" type="button" disabled><LockKeyhole size={15} aria-hidden="true" />{copy.gateLocked}</button>
          ) : (
            <Link className="button button-secondary pdf-gate" to={exportPath}>{copy.gate}<ArrowRight size={15} aria-hidden="true" /></Link>
          )}
        </div>
      </div>
    </div>
  );
}
