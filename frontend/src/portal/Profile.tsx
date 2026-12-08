import { useState } from 'react';
import { Laptop, Monitor, Smartphone, Unplug, UserRound } from 'lucide-react';
import { api } from '../api';
import { useAuth } from '../auth';
import { formatPortalDate } from './copy';
import { revokedSessionSchema, sessionsSchema, usePortalQuery } from './portalData';
import { ErrorNotice, Notice, PageHeading, usePortalCopy } from './portalUi';

function ActiveSessionsTable() {
  const { copy, lang } = usePortalCopy();
  const { session, signOut } = useAuth();
  const { resource, reload } = usePortalQuery('/api/v1/sessions', sessionsSchema);
  const [revoking, setRevoking] = useState<string>();
  const [revoked, setRevoked] = useState(false);
  const [error, setError] = useState<unknown>();
  const active = resource.state === 'ready'
    ? resource.data.sessions.filter((item) => item.revokedAt === null && Date.parse(item.expiresAt) > Date.now())
    : [];
  const clientTypes: Record<string, string> = { WEB: copy.web, MOBILE: copy.mobile, DESKTOP: copy.desktop };

  async function revoke(id: string) {
    if (revoking) return;
    setRevoking(id);
    setError(undefined);
    setRevoked(false);
    try {
      if (id === session?.sessionId) {
        await signOut();
        return;
      }
      const result = await api(`/api/v1/sessions/${encodeURIComponent(id)}`, {
        method: 'DELETE',
        schema: revokedSessionSchema,
      });
      if (result.sessionId !== id) throw new Error('Revocation response belongs to a different session');
      setRevoked(true);
      reload();
    } catch (failure) {
      setError(failure);
    } finally {
      setRevoking(undefined);
    }
  }

  return (
    <section className="portal-card portal-table-card">
      <div className="portal-card-heading">
        <h2>{copy.sessions}</h2>
        <span className="mono portal-muted">{resource.state === 'ready' ? active.length : '—'}</span>
      </div>
      {resource.state === 'loading' && <p className="portal-empty" role="status">{copy.loading}</p>}
      {resource.state === 'error' && <ErrorNotice error={resource.error} retry={reload} />}
      {resource.state === 'ready' && active.length === 0 && <p className="portal-empty">{copy.noSessions}</p>}
      {revoked && <Notice tone="good">{copy.revoked}</Notice>}
      {error !== undefined && <ErrorNotice error={error} />}
      {active.length > 0 && (
        <table className="portal-table portal-sessions-table" aria-label={copy.sessions} role="table">
          <thead>
            <tr>
              <th scope="col">{copy.device}</th>
              <th scope="col">{copy.client}</th>
              <th scope="col">{copy.expires}</th>
              <th scope="col">{copy.sessionActions}</th>
            </tr>
          </thead>
          <tbody>
            {active.map((item) => {
              const Icon = item.clientType === 'MOBILE' ? Smartphone : item.clientType === 'DESKTOP' ? Monitor : Laptop;
              return (
                <tr key={item.id}>
                  <td data-label={copy.device}>
                    <div className="portal-device">
                      <Icon aria-hidden="true" size={18} />
                      <div>
                        <strong>{item.deviceLabel || '—'}</strong>
                        {session?.sessionId === item.id && <span className="portal-muted">{copy.currentDevice}</span>}
                      </div>
                    </div>
                  </td>
                  <td data-label={copy.client}>{clientTypes[item.clientType] ?? item.clientType}</td>
                  <td data-label={copy.expires}><time dateTime={item.expiresAt}>{formatPortalDate(item.expiresAt, lang)}</time></td>
                  <td data-label={copy.sessionActions}>
                    <button type="button" className="button button-secondary" disabled={revoking !== undefined} onClick={() => void revoke(item.id)}>
                      <Unplug aria-hidden="true" size={15} /> {revoking === item.id ? copy.saving : copy.revoke}
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </section>
  );
}

export default function Profile() {
  const { copy } = usePortalCopy();
  const { session } = useAuth();

  return (
    <>
      <PageHeading title={copy.profile} intro={copy.profileIntro} />
      <section className="portal-card portal-profile-card">
        <div className="portal-card-heading">
          <h2>{copy.employeeContract}</h2>
          <UserRound aria-hidden="true" size={21} />
        </div>
        <dl className="portal-definitions">
          <div><dt>{copy.employeeName}</dt><dd>{session?.fullName || copy.unavailable}</dd></div>
          <div><dt>{copy.contractNo}</dt><dd className={session?.contractNo ? 'mono' : undefined}>{session?.contractNo || copy.unavailable}</dd></div>
          <div><dt>{copy.role}</dt><dd className="mono">{session?.role ?? '—'}</dd></div>
          <div><dt>{copy.employeeId}</dt><dd className="mono">{session?.userId ?? '—'}</dd></div>
          {session?.orgId && <div><dt>{copy.organization}</dt><dd className="mono">{session.orgId}</dd></div>}
        </dl>
      </section>
      <ActiveSessionsTable />
    </>
  );
}
