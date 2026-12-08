import { useState } from 'react';
import { ArrowUpRight, CheckCircle2, ChevronRight, Layers3, ListFilter, Search } from 'lucide-react';
import { Link } from 'react-router-dom';
import { useAuth } from '../auth';
import { formatPortalDate } from './copy';
import { lotPath, lotStatuses, revisionsSchema, useLots, usePortalQuery, type Lot } from './portalData';
import { ErrorNotice, PageHeading, Status, usePortalCopy } from './portalUi';

function LotInspector({ lot }: { lot: Lot }) {
  const { copy, lang } = usePortalCopy();
  const { session } = useAuth();
  const { resource: history, reload } = usePortalQuery(
    `${lotPath(lot.lotCode)}/revisions`,
    revisionsSchema,
    true,
  );
  const effective = lot.effectiveRevision < 0 ? '—' : `Rev. ${lot.effectiveRevision}`;
  const revisions = history.state === 'ready'
    ? [...history.data.revisions].sort((left, right) => right.revNo - left.revNo)
    : [];

  return (
    <aside className="portal-card portal-inspector" aria-label={copy.detail}>
      <div className="portal-card-heading">
        <h2>{copy.detail}</h2>
        <Layers3 aria-hidden="true" size={20} />
      </div>
      <div className="portal-inspector-title">
        <h3 className="mono">{lot.lotCode}</h3>
        <Status value={lot.status} />
      </div>
      <dl className="portal-definitions">
        <div><dt>{copy.revision}</dt><dd className="mono">{effective}</dd></div>
        <div><dt>{copy.weight}</dt><dd className="mono">{lot.netWmt ?? '—'}</dd></div>
        <div><dt>{copy.plate}</dt><dd className="mono">{lot.truckPlate ?? '—'}</dd></div>
        <div>
          <dt>{copy.updated}</dt>
          <dd><time dateTime={lot.updatedAt}>{formatPortalDate(lot.updatedAt, lang)}</time></dd>
        </div>
      </dl>
      {lot.effectiveRevision >= 0 && lot.currHash && (
        <div className="portal-hash-field">
          <span>{copy.headHash}</span>
          <code className="mono">{lot.currHash}</code>
        </div>
      )}
      <div className="portal-history">
        <h3>{copy.history}</h3>
        {history.state === 'loading' && <p className="portal-muted" role="status">{copy.loading}</p>}
        {history.state === 'unavailable' && <p className="portal-muted">{copy.historyUnavailable}</p>}
        {history.state === 'error' && <ErrorNotice error={history.error} retry={reload} />}
        {history.state === 'ready' && revisions.length === 0 && <p className="portal-muted">{copy.noRevision}</p>}
        {revisions.length > 0 && (
          <ol className="portal-revision-list">
            {revisions.map((revision) => (
              <li key={revision.revNo}>
                <span className="mono">Rev. {revision.revNo}</span>
                {revision.revNo === lot.effectiveRevision && <span className="portal-effective">{copy.effective}</span>}
                {revision.createdAt && <time dateTime={revision.createdAt}>{formatPortalDate(revision.createdAt, lang)}</time>}
                <code className="mono">{revision.pdfSha256}</code>
              </li>
            ))}
          </ol>
        )}
      </div>
      {session?.role === 'LAB_AUDITOR' && lot.status !== 'VOIDED' && (
        <Link className="button button-secondary portal-inspector-link" to={`/portal/lab?lot=${encodeURIComponent(lot.lotCode)}`}>
          {copy.transition} <ArrowUpRight aria-hidden="true" size={16} />
        </Link>
      )}
      {session?.role === 'CUSTOMS_BUYER' && (
        <Link className="button button-secondary portal-inspector-link" to={`/portal/export-gate?lot=${encodeURIComponent(lot.lotCode)}`}>
          {copy.exportGate} <ArrowUpRight aria-hidden="true" size={16} />
        </Link>
      )}
    </aside>
  );
}

export default function Overview() {
  const { copy, lang } = usePortalCopy();
  const { resource, reload } = useLots();
  const [search, setSearch] = useState('');
  const [status, setStatus] = useState('');
  const [selected, setSelected] = useState('');

  const lots = resource.state === 'ready' ? resource.data.lots : [];
  const term = search.trim().toLowerCase();
  const filtered = lots.filter((lot) => (
    (!status || lot.status === status) &&
    (lot.lotCode.toLowerCase().includes(term) || lot.truckPlate?.toLowerCase().includes(term))
  ));
  const current = filtered.find((lot) => lot.lotCode === selected) ?? filtered[0];
  const metrics = [
    { label: copy.lotsTotal, value: lots.length, icon: Layers3 },
    { label: copy.lotsActive, value: lots.filter((lot) => lot.status === 'ACTIVE').length, icon: ListFilter },
    { label: copy.lotsApproved, value: lots.filter((lot) => lot.status === 'APPROVED').length, icon: CheckCircle2 },
  ];

  return (
    <>
      <PageHeading title={copy.overview} intro={copy.overviewIntro} />
      <div className="portal-metrics">
        {metrics.map(({ label, value, icon: Icon }) => (
          <div className="portal-card portal-metric" key={label}>
            <Icon aria-hidden="true" size={20} />
            <span>{label}</span>
            <strong className="mono">{resource.state === 'ready' ? value.toLocaleString(lang) : '—'}</strong>
          </div>
        ))}
      </div>
      <div className="portal-overview-grid">
        <section className="portal-card portal-table-card" aria-label={copy.lotRegister}>
          <div className="portal-card-heading">
            <h2>{copy.lotRegister}</h2>
            <span className="mono portal-muted">{resource.state === 'ready' ? filtered.length : '—'}</span>
          </div>
          <div className="portal-filter">
            <label className="portal-search">
              <Search aria-hidden="true" size={16} />
              <input aria-label={copy.filterLabel} placeholder={copy.search} value={search} onChange={(event) => setSearch(event.target.value)} />
            </label>
            <select aria-label={copy.status} value={status} onChange={(event) => setStatus(event.target.value)}>
              <option value="">{copy.allStatuses}</option>
              {lotStatuses.map((value) => <option key={value} value={value}>{value}</option>)}
            </select>
          </div>
          {resource.state === 'loading' && <p className="portal-empty" role="status">{copy.loading}</p>}
          {resource.state === 'error' && <ErrorNotice error={resource.error} retry={reload} />}
          {resource.state === 'ready' && filtered.length === 0 && (
            <p className="portal-empty">{lots.length === 0 ? copy.noLots : copy.noMatches}</p>
          )}
          {filtered.length > 0 && (
            <table className="portal-table portal-lots-table" aria-label={copy.lotRegister} role="table">
              <thead>
                <tr><th scope="col">{copy.code}</th><th scope="col">{copy.status}</th><th scope="col">{copy.revision}</th><th scope="col">{copy.weight}</th></tr>
              </thead>
              <tbody>
                {filtered.map((lot) => (
                  <tr key={lot.lotCode} data-selected={lot.lotCode === current?.lotCode || undefined}>
                    <td data-label={copy.code}>
                      <button type="button" className="portal-lot-button mono" onClick={() => setSelected(lot.lotCode)} aria-pressed={lot.lotCode === current?.lotCode}>
                        {lot.lotCode} <ChevronRight aria-hidden="true" size={14} />
                      </button>
                    </td>
                    <td data-label={copy.status}><Status value={lot.status} /></td>
                    <td data-label={copy.revision} className="mono">{lot.effectiveRevision < 0 ? '—' : `Rev. ${lot.effectiveRevision}`}</td>
                    <td data-label={copy.weight} className="mono">{lot.netWmt ?? '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
        {current && <LotInspector lot={current} />}
      </div>
    </>
  );
}
