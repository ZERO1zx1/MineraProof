import { useState } from 'react';
import { Link2, ShieldCheck } from 'lucide-react';
import { api } from '../api';
import { formatPortalDate } from './copy';
import { auditLogSchema, auditVerificationSchema, usePortalQuery, type AuditRow, type AuditVerification } from './portalData';
import { ErrorNotice, Notice, PageHeading, usePortalCopy } from './portalUi';

function AuditChainTable({ rows }: { rows: AuditRow[] }) {
  const { copy, lang } = usePortalCopy();
  const columns = [
    copy.sequence, copy.eventTime, copy.actor, copy.event, copy.entity, copy.previousHash, copy.currentHash,
  ];
  return (
    <table className="portal-table portal-audit-table" aria-label={copy.auditLog} role="table">
      <thead>
        <tr>{columns.map((label) => <th key={label} scope="col">{label}</th>)}</tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.seq}>
            <td data-label={copy.sequence} className="mono">{row.seq}</td>
            <td data-label={copy.eventTime}><time dateTime={row.created_at}>{formatPortalDate(row.created_at, lang)}</time></td>
            <td data-label={copy.actor}>
              <span className="mono">{row.actor_role ?? '—'}</span>
              {row.actor_passport_id && <small className="portal-actor-id mono">{row.actor_passport_id}</small>}
            </td>
            <td data-label={copy.event} className="mono">{row.event_type}</td>
            <td data-label={copy.entity} className="mono">{row.entity_ref ?? '—'}</td>
            <td data-label={copy.previousHash}><code className="mono">{row.prev_hash}</code></td>
            <td data-label={copy.currentHash}><code className="mono">{row.curr_hash}</code></td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export default function Audit() {
  const { copy } = usePortalCopy();
  const { resource, reload } = usePortalQuery('/api/v1/audit/logs?chain_id=core', auditLogSchema, true);
  const [pending, setPending] = useState(false);
  const [verification, setVerification] = useState<AuditVerification>();
  const [error, setError] = useState<unknown>();

  async function verify() {
    if (pending) return;
    setPending(true);
    setError(undefined);
    setVerification(undefined);
    try {
      const result = await api('/api/v1/audit/verify?chain_id=core', { schema: auditVerificationSchema });
      setVerification(result);
      if (resource.state === 'ready') reload();
    } catch (failure) {
      setError(failure);
    } finally {
      setPending(false);
    }
  }

  return (
    <>
      <PageHeading
        title={copy.audit}
        intro={copy.auditIntro}
        action={(
          <button type="button" className="button button-primary" disabled={pending} onClick={() => void verify()}>
            <ShieldCheck aria-hidden="true" size={17} /> {pending ? copy.loading : copy.verifyChain}
          </button>
        )}
      />
      {error !== undefined && <ErrorNotice error={error} />}
      {verification && (
        <Notice tone={verification.valid && verification.checked !== 0 ? 'good' : verification.valid ? 'neutral' : 'bad'}>
          {verification.valid ? (
            verification.checked === 0 ? copy.auditEmptyVerified : (
              <>{copy.chainOk} · {copy.checked} <strong className="mono">{verification.checked}</strong></>
            )
          ) : (
            <>{copy.chainBroken} · {copy.brokenAt} <strong className="mono">{verification.broken_at_seq}</strong></>
          )}
        </Notice>
      )}
      <section className="portal-card portal-table-card portal-audit-card">
        <div className="portal-card-heading">
          <h2>{copy.auditLog}</h2>
          <span className="portal-card-meta mono"><Link2 aria-hidden="true" size={17} /> SHA-256</span>
        </div>
        <AuditChainTable rows={resource.state === 'ready' ? resource.data.logs : []} />
        {resource.state === 'loading' && <p className="portal-empty" role="status">{copy.loading}</p>}
        {resource.state === 'unavailable' && <p className="portal-empty">{copy.auditUnavailable}</p>}
        {resource.state === 'error' && <ErrorNotice error={resource.error} retry={reload} />}
        {resource.state === 'ready' && resource.data.logs.length === 0 && <p className="portal-empty">{copy.noAudit}</p>}
      </section>
    </>
  );
}
