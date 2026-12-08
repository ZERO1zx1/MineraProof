import { useState } from 'react';
import { CheckCircle2, CirclePause, LockKeyhole, ShieldX } from 'lucide-react';
import { useSearchParams } from 'react-router-dom';
import { api } from '../api';
import { decisionAllowed, decisions, lotPath, savedDecisionSchema, useLots, type Decision } from './portalData';
import { ErrorNotice, LotPicker, Notice, PageHeading, Status, usePortalCopy } from './portalUi';

const decisionIcons = { APPROVE: CheckCircle2, HOLD: CirclePause, BLOCK: ShieldX };

export default function ExportGate() {
  const { copy } = usePortalCopy();
  const { resource, reload } = useLots();
  const [params, setParams] = useSearchParams();
  const [pending, setPending] = useState<Decision>();
  const [result, setResult] = useState<{ lotCode: string; status: string }>();
  const [error, setError] = useState<unknown>();
  const lots = resource.state === 'ready' ? resource.data.lots : [];
  const lot = lots.find((entry) => entry.lotCode === params.get('lot'));
  const labels = { APPROVE: copy.approve, HOLD: copy.hold, BLOCK: copy.block };

  async function record(decision: Decision) {
    if (pending || !lot || !decisionAllowed(lot, decision)) return;
    setPending(decision);
    setError(undefined);
    setResult(undefined);
    try {
      const saved = await api(`${lotPath(lot.lotCode)}/export-decision`, {
        method: 'POST',
        json: { decision },
        schema: savedDecisionSchema,
      });
      if (saved.lotCode !== lot.lotCode) throw new Error('Decision response belongs to a different lot');
      setResult(saved);
      reload();
    } catch (failure) {
      setError(failure);
      reload();
    } finally {
      setPending(undefined);
    }
  }

  return (
    <>
      <PageHeading title={copy.exportGate} intro={copy.exportIntro} />
      <section className="portal-card portal-form-card" aria-label={copy.exportGate}>
        {resource.state === 'loading' && <p className="portal-muted" role="status">{copy.loading}</p>}
        {resource.state === 'error' && <ErrorNotice error={resource.error} retry={reload} />}
        {resource.state === 'ready' && lots.length === 0 && <p className="portal-muted">{copy.noLots}</p>}
        {lots.length > 0 && (
          <LotPicker
            lots={lots}
            value={lot?.lotCode ?? ''}
            disabled={pending !== undefined}
            onChange={(lotCode) => {
              setResult(undefined);
              setError(undefined);
              setParams(lotCode ? { lot: lotCode } : {}, { replace: true });
            }}
          />
        )}
        {result && result.lotCode === params.get('lot') && (
          <Notice tone="good">
            {copy.savedDecision} <span className="mono">{result.lotCode}</span> <Status value={result.status} />
          </Notice>
        )}
        {error !== undefined && <ErrorNotice error={error} />}
        {lot ? (
          <div className="portal-form">
            <div className="portal-export-details">
              <div><span>{copy.revision}</span><strong className="mono">{lot.effectiveRevision < 0 ? '—' : `Rev. ${lot.effectiveRevision}`}</strong></div>
              <div><span>{copy.status}</span><Status value={lot.status} /></div>
            </div>
            {lot.status === 'VOIDED'
              ? <Notice tone="bad"><span className="mono">VOIDED</span> · {copy.exportRule}</Notice>
              : <p className="portal-muted">{copy.actionUnavailable}</p>}
          </div>
        ) : resource.state === 'ready' && lots.length > 0 && <p className="portal-muted">{copy.exportPending}</p>}
        <div className="portal-decisions">
          {decisions.map((decision) => {
            const Icon = decision === 'APPROVE' && lot?.status === 'VOIDED' ? LockKeyhole : decisionIcons[decision];
            return (
              <button
                key={decision}
                type="button"
                className={`button ${decision === 'APPROVE' ? 'button-primary' : 'button-secondary'}`}
                disabled={pending !== undefined || !decisionAllowed(lot, decision)}
                onClick={() => void record(decision)}
              >
                <Icon aria-hidden="true" size={17} /> {pending === decision ? copy.saving : labels[decision]}
              </button>
            );
          })}
        </div>
      </section>
    </>
  );
}
