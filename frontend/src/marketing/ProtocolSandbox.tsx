import { ArrowRight, Check, CircleAlert, Fingerprint, GitMerge, Link2, QrCode, RefreshCcw, Server, Timer, Wifi, WifiOff } from 'lucide-react';
import QRCode from 'qrcode';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useLanguage } from '../i18n';
import { sha256 } from '../verify/sha256';
import { marketing } from './copy';
import { sandboxCopy, type SandboxCopy } from './sandboxCopy';

const tabIds = ['login', 'offline', 'audit'];
const tabIcons = [QrCode, GitMerge, Link2];

export function ProtocolSandbox() {
  const { lang } = useLanguage();
  const copy = marketing[lang];
  const steps = sandboxCopy[lang];
  const [activeTab, setActiveTab] = useState(0);
  const tabButtons = useRef<(HTMLButtonElement | null)[]>([]);

  function navigateTabs(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const last = tabIds.length - 1;
    let next: number;
    switch (event.key) {
      case 'ArrowLeft': next = index === 0 ? last : index - 1; break;
      case 'ArrowRight': next = index === last ? 0 : index + 1; break;
      case 'Home': next = 0; break;
      case 'End': next = last; break;
      default: return;
    }
    event.preventDefault();
    setActiveTab(next);
    tabButtons.current[next]?.focus();
  }

  return (
    <section id="protocol" className="mp-section mp-protocol" aria-labelledby="protocol-heading">
      <div className="wrap">
        <div className="mp-section-heading">
          <div>
            <h2 id="protocol-heading">{copy.sandboxTitle}</h2>
            <p>{copy.sandboxBody}</p>
          </div>
        </div>
        <div className="mp-sandbox">
          <div className="mp-tabs" role="tablist" aria-label={copy.sandboxTitle}>
            {tabIds.map((id, index) => {
              const Icon = tabIcons[index];
              return <button key={id} type="button" id={`protocol-tab-${id}`} role="tab"
                aria-selected={index === activeTab} aria-controls={`protocol-panel-${id}`} tabIndex={index === activeTab ? 0 : -1}
                ref={element => { tabButtons.current[index] = element; }}
                onClick={() => setActiveTab(index)} onKeyDown={event => navigateTabs(event, index)}>
                <Icon size={18} aria-hidden="true" />
                {copy.sandboxTabs[index]}
              </button>;
            })}
          </div>
          <div className="mp-panel" id="protocol-panel-login" aria-labelledby="protocol-tab-login" role="tabpanel" hidden={activeTab !== 0}>
            <AuthDemo copy={steps} />
          </div>
          <div className="mp-panel" id="protocol-panel-offline" aria-labelledby="protocol-tab-offline" role="tabpanel" hidden={activeTab !== 1}>
            <OfflineDemo copy={steps} />
          </div>
          <div className="mp-panel" id="protocol-panel-audit" aria-labelledby="protocol-tab-audit" role="tabpanel" hidden={activeTab !== 2}>
            <AuditDemo copy={steps} />
          </div>
        </div>
      </div>
    </section>
  );
}

const duration = 60;
const matchCode = '482';

function AuthDemo({ copy }: { copy: SandboxCopy }) {
  const [qr, setQr] = useState('');
  const [expiresAt, setExpiresAt] = useState(0);
  const [now, setNow] = useState(0);
  const [approved, setApproved] = useState(false);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState(false);
  const seconds = Math.max(0, Math.ceil((expiresAt - now) / 1000));
  const expired = expiresAt > 0 && !approved && seconds === 0;
  const running = expiresAt > 0 && !approved && !expired;

  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, [running]);

  async function createChallenge() {
    setGenerating(true);
    setError(false);
    try {
      const nextQr = await QRCode.toDataURL('MineraProof protocol simulation • Demo code 482', { width: 116, margin: 2 });
      const start = Date.now();
      setQr(nextQr);
      setApproved(false);
      setNow(start);
      setExpiresAt(start + duration * 1000);
    } catch {
      setError(true);
    } finally {
      setGenerating(false);
    }
  }

  function approveChallenge() {
    if (Date.now() < expiresAt) setApproved(true);
    else setNow(Date.now());
  }

  return (
    <>
      <h3>{copy.authTitle}</h3>
      <p>{copy.authBody}</p>
      <div className="mp-demo-grid">
        <div className="mp-demo-card">
          <div className="mp-demo-card-title"><QrCode size={18} aria-hidden="true" />{copy.challenge}</div>
          <div className="mp-challenge">
            {running ? <img className="mp-demo-qr" src={qr} alt={copy.qrLabel} width="116" height="116" />
              : <span className="mp-demo-qr mp-demo-qr-empty" aria-hidden="true"><QrCode size={36} /></span>}
            <div>
              <div className="mp-demo-label">{copy.matchCode}</div>
              <div className="mp-demo-code mono">{running || approved ? matchCode : '—'}</div>
              <div className="mp-demo-label mono" role="timer"><Timer size={15} aria-hidden="true" />{expiresAt ? seconds : duration}s</div>
            </div>
          </div>
          <button className="button button-secondary" type="button" disabled={generating} onClick={() => void createChallenge()}>{expiresAt ? copy.newQr : copy.createQr}</button>
        </div>
        <div className="mp-demo-card">
          <div className="mp-demo-card-title"><Fingerprint size={18} aria-hidden="true" />{copy.mobileCheck}</div>
          {running ? <>
            <div className="mp-challenge mp-mobile-challenge">
              <Fingerprint size={28} aria-hidden="true" />
              <div>
                <div className="mp-demo-label">{copy.matchCode}</div>
                <div className="mp-demo-code mono">{matchCode}</div>
              </div>
            </div>
            <button className="button button-primary" type="button" onClick={approveChallenge}>{copy.approve}</button>
          </> : <p className={`mp-demo-message${approved ? ' is-success' : expired ? ' is-error' : ''}`} role="status">{approved ? copy.approved : expired ? copy.expired : copy.waiting}</p>}
          {error && <p className="mp-demo-message is-error" role="alert">{copy.qrError}</p>}
        </div>
      </div>
    </>
  );
}

function OfflineDemo({ copy }: { copy: SandboxCopy }) {
  const [phase, setPhase] = useState<'offline' | 'queued' | 'conflict'>('offline');
  const conflict = phase === 'conflict';
  const fields = [
    { localLabel: copy.revision, serverLabel: copy.current, local: 'Rev.1', server: 'Rev.2' },
    { localLabel: copy.weight, serverLabel: copy.weight, local: '21.640 wmt', server: '21.510 wmt' },
    { localLabel: copy.plate, serverLabel: copy.plate, local: 'DEMO-026', server: 'DEMO-026' },
  ];

  return (
    <>
      <h3>{copy.offlineTitle}</h3>
      <p>{copy.offlineBody}</p>
      <div className="mp-sync-status" role="status">
        {conflict ? <Wifi size={18} aria-hidden="true" /> : <WifiOff size={18} aria-hidden="true" />}
        {conflict ? copy.lan : copy.offline}
        {phase === 'queued' && <code>{copy.outbox}</code>}
        {conflict && <code className="is-error">409 SYNC_CONFLICT</code>}
      </div>
      {conflict && <>
        <div className="mp-diff">
          <div className="mp-diff-heading"><Server size={15} aria-hidden="true" />{copy.localCopy}</div>
          <div className="mp-diff-heading"><Server size={15} aria-hidden="true" />{copy.serverCopy}</div>
          {fields.map(field => (
            <div className="mp-diff-pair" key={field.localLabel}>
              <div className={field.local !== field.server ? 'mp-diff-removed' : undefined}><span>{field.localLabel}</span><code>{field.local}</code></div>
              <div className={field.local !== field.server ? 'mp-diff-added' : undefined}><span>{field.serverLabel}</span><code>{field.server}</code></div>
            </div>
          ))}
        </div>
        <p className="mp-demo-message">{copy.conflict}</p>
      </>}
      <div className="mp-demo-actions">
        {phase === 'offline' && <button className="button button-primary" type="button" onClick={() => setPhase('queued')}>{copy.queue}<ArrowRight size={16} aria-hidden="true" /></button>}
        {phase === 'queued' && <button className="button button-primary" type="button" onClick={() => setPhase('conflict')}>{copy.reconnect}<ArrowRight size={16} aria-hidden="true" /></button>}
        {conflict && <button className="button button-secondary" type="button" onClick={() => setPhase('offline')}><RefreshCcw size={16} aria-hidden="true" />{copy.reset}</button>}
      </div>
    </>
  );
}

const chainId = 'sandbox';
const auditPayloads = ['LOT_DEMO|CREATED', 'LOT_DEMO|REVISION=2', 'LOT_DEMO|EXPORT_APPROVED'];
const digest = (value: string) => sha256(new TextEncoder().encode(value));

type ChainRow = { seq: number; payloadHash: string; previous: string; current: string };

function computeCurrent(seq: number, payload: string, previous: string) {
  return digest(`${chainId}|${seq}|${payload}|${previous.toLowerCase()}`);
}

async function createChain(): Promise<ChainRow[]> {
  const rows: ChainRow[] = [];
  let previous = 'GENESIS';
  for (const [index, payload] of auditPayloads.entries()) {
    const seq = index + 1;
    const payloadHash = await digest(payload);
    const current = await computeCurrent(seq, payloadHash, previous);
    rows.push({ seq, payloadHash, previous, current });
    previous = current;
  }
  return rows;
}

async function firstBrokenEntry(rows: ChainRow[]) {
  let previous = 'GENESIS';
  for (const row of rows) {
    if (row.previous !== previous || await computeCurrent(row.seq, row.payloadHash, row.previous) !== row.current) return row.seq;
    previous = row.current;
  }
  return 0;
}

function AuditDemo({ copy }: { copy: SandboxCopy }) {
  const [initialRows, setInitialRows] = useState<ChainRow[]>([]);
  const [replacement, setReplacement] = useState('');
  const [changed, setChanged] = useState(false);
  const [brokenAt, setBrokenAt] = useState<number>();
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState(false);
  const rows = changed ? initialRows.map(row => row.seq === 2 ? { ...row, payloadHash: replacement } : row) : initialRows;

  useEffect(() => {
    let mounted = true;
    Promise.all([createChain(), digest('LOT_DEMO|REVISION=3')]).then(([chain, changedHash]) => {
      if (!mounted) return;
      setInitialRows(chain);
      setReplacement(changedHash);
    }).catch(() => { if (mounted) setError(true); });
    return () => { mounted = false; };
  }, []);

  async function verifyChain() {
    setChecking(true);
    setError(false);
    try {
      setBrokenAt(await firstBrokenEntry(rows));
    } catch {
      setError(true);
    } finally {
      setChecking(false);
    }
  }

  function toggleRecord() {
    setChanged(!changed);
    setBrokenAt(undefined);
  }

  return (
    <>
      <h3>{copy.auditTitle}</h3>
      <p>{copy.auditBody}</p>
      {rows.length ? <>
        <ol className="mp-chain">
          {rows.map(row => <li key={row.seq} className={brokenAt === row.seq ? 'is-broken' : undefined}>
            <div className="mp-chain-event"><span className="mono">{String(row.seq).padStart(2, '0')}</span>{copy.eventNames[row.seq - 1]}</div>
            <div className="mp-chain-hashes mono"><code title={row.previous}>{row.previous.slice(0, 10)}{row.seq > 1 ? '…' : ''}</code><ArrowRight size={15} aria-hidden="true" /><code title={row.current}>{row.current.slice(0, 10)}…</code></div>
          </li>)}
        </ol>
        <details className="mp-chain-details">
          <summary>{copy.details}</summary>
          <p><code>SHA-256(chain_id | seq | payload_hash | prev_hash)</code></p>
          {rows.map(row => <div className="mp-chain-technical" key={row.seq}>
            <strong className="mono">#{row.seq}</strong>
            <dl>
              <dt>payload_hash</dt><dd><code>{row.payloadHash}</code></dd>
              <dt>prev_hash</dt><dd><code>{row.previous}</code></dd>
              <dt>curr_hash</dt><dd><code>{row.current}</code></dd>
            </dl>
          </div>)}
        </details>
        <div className="mp-demo-actions">
          <button className="button button-primary" type="button" disabled={checking} onClick={() => void verifyChain()}>{checking ? copy.checkingChain : copy.checkChain}</button>
          <button className="button button-secondary" type="button" disabled={checking} onClick={toggleRecord}>{changed ? copy.restoreRow : copy.editRow}</button>
        </div>
      </> : !error && <p role="status" className="mp-demo-message">{copy.auditLoading}</p>}
      {error && <p className="mp-demo-message is-error" role="alert">{copy.auditError}</p>}
      {brokenAt !== undefined && <p className={`mp-demo-message ${brokenAt ? 'is-error' : 'is-success'}`} role="status">
        {brokenAt ? <><CircleAlert size={17} aria-hidden="true" />{copy.chainBroken} <code>#{brokenAt}</code></> : <><Check size={17} aria-hidden="true" />{copy.chainValid}</>}
      </p>}
    </>
  );
}
