import { useRef, useState, type FormEvent } from 'react';
import { ArrowRight, FileCheck2, FileUp, LockKeyhole, ScanLine } from 'lucide-react';
import { useSearchParams } from 'react-router-dom';
import { api } from '../api';
import { readPdf } from '../verify/pdf_guard';
import { sha256 } from '../verify/sha256';
import { lotPath, savedRevisionSchema, useLots, type Lot } from './portalData';
import { ErrorNotice, LotPicker, Notice, PageHeading, Status, usePortalCopy } from './portalUi';

type Draft = {
  filename: string;
  pdfBytes: number;
  pdfSha256: string;
  idempotencyKey: string;
};

function createRequestId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
}

function RevisionForm({ lot, onRegistered, onPending }: {
  lot: Lot;
  onRegistered: (lot: string, revNo: number) => void;
  onPending: (pending: boolean) => void;
}) {
  const { copy } = usePortalCopy();
  const [draft, setDraft] = useState<Draft>();
  const [hashing, setHashing] = useState(false);
  const [invalid, setInvalid] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<unknown>();
  const request = useRef(0);

  async function readFile(file: File) {
    const revision = ++request.current;
    setHashing(true);
    setInvalid(false);
    setDraft(undefined);
    setError(undefined);
    try {
      const bytes = await readPdf(file);
      const pdfSha256 = await sha256(bytes);
      if (revision === request.current) {
        setDraft({
          filename: file.name,
          pdfBytes: bytes.byteLength,
          pdfSha256,
          idempotencyKey: createRequestId(),
        });
      }
    } catch {
      if (revision === request.current) setInvalid(true);
    } finally {
      if (revision === request.current) setHashing(false);
    }
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!draft || saving || lot.status === 'VOIDED') return;
    setSaving(true);
    onPending(true);
    setError(undefined);
    try {
      const saved = await api(`${lotPath(lot.lotCode)}/revisions/portal`, {
        method: 'POST',
        json: {
          pdfSha256: draft.pdfSha256,
          pdfBytes: draft.pdfBytes,
          eofClean: true,
          idempotencyKey: draft.idempotencyKey,
        },
        schema: savedRevisionSchema,
      });
      if (saved.lotCode !== lot.lotCode || saved.pdfSha256.toLowerCase() !== draft.pdfSha256) {
        throw new Error('Revision response does not match the submitted lot and hash');
      }
      onRegistered(saved.lotCode, saved.revNo);
    } catch (failure) {
      setError(failure);
    } finally {
      setSaving(false);
      onPending(false);
    }
  }

  return (
    <form className="portal-form" onSubmit={(event) => void submit(event)}>
      <div className="portal-transition mono">
        <span>{lot.effectiveRevision < 0 ? '—' : `Rev. ${lot.effectiveRevision}`}</span>
        <ArrowRight aria-hidden="true" size={18} />
        <strong>Rev. {lot.effectiveRevision + 1}</strong>
        <Status value={lot.status} />
      </div>
      {lot.status === 'VOIDED' ? (
        <Notice tone="bad"><span className="mono">VOIDED</span> · {copy.voidedRevision}</Notice>
      ) : (
        <>
          <label className="portal-file-picker">
            <FileUp aria-hidden="true" size={23} />
            <span>
              <strong>{hashing ? copy.checkPdf : draft ? copy.changePdf : copy.selectPdf}</strong>
              {draft && <span className="portal-filename mono">{draft.filename}</span>}
            </span>
            <input
              type="file"
              accept="application/pdf,.pdf"
              disabled={saving}
              onChange={(event) => {
                const file = event.currentTarget.files?.[0];
                event.currentTarget.value = '';
                if (file) void readFile(file);
              }}
            />
          </label>
          <p className="portal-field-help"><LockKeyhole aria-hidden="true" size={14} />{copy.pdfLocal}</p>
          {invalid && <Notice tone="bad">{copy.invalidPdf}</Notice>}
          {draft && <div className="portal-hash-field"><span>{copy.hash}</span><code className="mono">{draft.pdfSha256}</code></div>}
          {error !== undefined && <ErrorNotice error={error} />}
          <button type="submit" className="button button-primary portal-action" disabled={!draft || saving}>
            <FileCheck2 aria-hidden="true" size={17} /> {saving ? copy.saving : copy.approveRevision}
          </button>
        </>
      )}
    </form>
  );
}

export default function Lab() {
  const { copy } = usePortalCopy();
  const { resource, reload } = useLots();
  const [params, setParams] = useSearchParams();
  const [registered, setRegistered] = useState<{ lotCode: string; revNo: number }>();
  const [pending, setPending] = useState(false);
  const lots = resource.state === 'ready' ? resource.data.lots : [];
  const requestedLot = params.get('lot');
  const selected = lots.find((lot) => lot.lotCode === requestedLot);

  return (
    <>
      <PageHeading title={copy.lab} intro={copy.labIntro} />
      <section className="portal-card portal-form-card">
        <div className="portal-card-heading">
          <h2>{copy.transition}</h2>
          <ScanLine size={21} aria-hidden="true" />
        </div>
        {resource.state === 'loading' && <p className="portal-muted" role="status">{copy.loading}</p>}
        {resource.state === 'error' && <ErrorNotice error={resource.error} retry={reload} />}
        {resource.state === 'ready' && lots.length === 0 && <p className="portal-muted">{copy.noLots}</p>}
        {registered && (
          <Notice tone="good">
            {copy.savedRevision} <span className="mono">{registered.lotCode} · Rev. {registered.revNo}</span>
          </Notice>
        )}
        {lots.length > 0 && (
          <LotPicker
            lots={lots}
            value={selected?.lotCode ?? ''}
            disabled={pending}
            onChange={(lotCode) => {
              setRegistered(undefined);
              setParams(lotCode ? { lot: lotCode } : {}, { replace: true });
            }}
          />
        )}
        {selected && (
          <RevisionForm
            key={selected.lotCode}
            lot={selected}
            onPending={setPending}
            onRegistered={(lotCode, revNo) => {
              setRegistered({ lotCode, revNo });
              reload();
            }}
          />
        )}
      </section>
    </>
  );
}
