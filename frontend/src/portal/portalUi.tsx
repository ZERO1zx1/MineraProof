import type { ReactNode } from 'react';
import { AlertCircle, CheckCircle2, RotateCw } from 'lucide-react';
import { useLanguage } from '../i18n';
import { ApiError } from '../api';
import { portalCopy } from './copy';
import type { Lot } from './portalData';

export function usePortalCopy() {
  const { lang } = useLanguage();
  return { lang, copy: portalCopy(lang) };
}

export function PageHeading({ title, intro, action }: { title: string; intro: string; action?: ReactNode }) {
  return (
    <div className="portal-page-heading" data-enter>
      <div>
        <h1>{title}</h1>
        <p>{intro}</p>
      </div>
      {action}
    </div>
  );
}

export function Status({ value }: { value: string }) {
  const tone = ['ACTIVE', 'APPROVED', 'VERIFIED'].includes(value)
    ? 'good'
    : ['VOIDED', 'TAMPERED', 'BLOCKED'].includes(value)
      ? 'bad'
      : value === 'HOLD'
        ? 'hold'
        : 'neutral';
  return <span className={`portal-status portal-status-${tone} mono`}>{value}</span>;
}

export function Notice({ children, tone = 'neutral' }: {
  children: ReactNode;
  tone?: 'bad' | 'good' | 'neutral';
}) {
  const Icon = tone === 'good' ? CheckCircle2 : AlertCircle;
  return (
    <div className={`portal-notice portal-notice-${tone}`} role={tone === 'bad' ? 'alert' : 'status'}>
      <Icon aria-hidden="true" size={17} />
      <div>{children}</div>
    </div>
  );
}

export function ErrorNotice({ error, retry }: { error: unknown; retry?: () => void }) {
  const { copy } = usePortalCopy();
  return (
    <Notice tone="bad">
      {retry ? copy.loadFailed : copy.apiFailed}
      {error instanceof ApiError && error.code && <span className="portal-error-code mono">{error.code}</span>}
      {retry && (
        <button type="button" className="button button-secondary portal-retry" onClick={retry}>
          <RotateCw size={14} aria-hidden="true" /> {copy.retry}
        </button>
      )}
    </Notice>
  );
}

export function LotPicker({ lots, value, onChange, disabled }: {
  lots: Lot[];
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
}) {
  const { copy } = usePortalCopy();
  return (
    <label className="portal-field">
      <span>{copy.code}</span>
      <select value={value} disabled={disabled} onChange={(event) => onChange(event.target.value)}>
        <option value="">{copy.pickLot}</option>
        {lots.map((lot) => <option key={lot.lotCode} value={lot.lotCode}>{lot.lotCode}</option>)}
      </select>
    </label>
  );
}
