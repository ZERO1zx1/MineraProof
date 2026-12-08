import { Fingerprint, QrCode, RefreshCw, ScanLine, Smartphone } from 'lucide-react';
import { useState } from 'react';
import { Navigate, useLocation } from 'react-router-dom';
import { useAuth } from '../auth';
import { useLanguage } from '../i18n';
import { Navbar } from '../marketing/Navbar';
import { useRemoteLogin } from './useRemoteLogin';
import './login.css';

function RemoteQrCard() {
  const { t } = useLanguage();
  const [attempt, setAttempt] = useState(0);
  const { phase, qr, remaining } = useRemoteLogin(attempt);
  const status = {
    connecting: t.qrConnecting, waiting: t.qrWaiting, expired: t.qrExpired,
    unavailable: t.qrUnavailable, malformed: t.qrMalformed, exchange: t.qrExchange, rejected: t.qrRejected,
  }[phase];
  const ready = phase === 'waiting' && qr && remaining > 0 && qr.deadline > Date.now();
  const failed = ['expired', 'unavailable', 'malformed', 'rejected'].includes(phase);
  return (
    <section className="login-card" aria-label={t.qrAlt}>
      <div className="login-qr-frame">
        {ready ? <img src={qr.src} alt={t.qrAlt} width="256" height="256" /> : <QrCode size={57} strokeWidth={1} aria-hidden="true" />}
      </div>
      <p className="login-status" data-failed={failed} role="status"><span />{status}</p>
      {ready && (
        <>
          <dl className="login-code-grid">
            <div><dt>{t.matchCode}</dt><dd className="mono match-code">{qr.code}</dd></div>
            <div><dt>{t.remaining}</dt><dd className="mono" role="timer">{remaining}s</dd></div>
          </dl>
          <progress max="60" value={remaining} aria-label={t.remaining} />
          <details className="login-details">
            <summary>{t.details}</summary>
            <label htmlFor="challenge-value">{t.qrManual}</label>
            <textarea id="challenge-value" readOnly rows={3} value={qr.payload} />
          </details>
        </>
      )}
      {failed && <button type="button" className="button button-primary" onClick={() => setAttempt((value) => value + 1)}><RefreshCw size={16} />{t.qrNew}</button>}
    </section>
  );
}

export default function Login() {
  const { t } = useLanguage();
  const { session } = useAuth();
  const { state } = useLocation();
  const returnTo = typeof state?.returnTo === 'string' && /^\/portal(?:\/|$)/.test(state.returnTo)
    ? state.returnTo : '/portal/overview';
  if (session) return <Navigate to={returnTo} replace />;
  const icons = [Smartphone, ScanLine, Fingerprint];
  return (
    <>
      <Navbar />
      <main id="main-content" className="wrap login-layout" data-enter>
        <div className="login-description">
          <p className="eyebrow">{t.portal}</p>
          <h1>{t.login}</h1>
          <p className="page-description">{t.signInCopy}</p>
          <ol className="login-steps">
            {t.signInSteps.map((step, index) => {
              const Icon = icons[index];
              return <li key={step}><Icon size={18} aria-hidden="true" />{step}</li>;
            })}
          </ol>
        </div>
        <RemoteQrCard />
      </main>
    </>
  );
}
