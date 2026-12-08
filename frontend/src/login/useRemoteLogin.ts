import QRCode from 'qrcode';
import { useEffect, useState } from 'react';
import { exchangeTicket, websocketUrl } from '../api';
import { challengePath, clientLabel, mobileQrPayload, readEventStream, readMessage, windowMs } from './protocol';

export type Phase = 'connecting' | 'waiting' | 'expired' | 'unavailable' | 'malformed' | 'exchange' | 'rejected';
type Qr = { src: string; payload: string; code: string; deadline: number };

export function useRemoteLogin(attempt: number) {
  const [phase, setPhase] = useState<Phase>('connecting');
  const [qr, setQr] = useState<Qr | null>(null);
  const [remaining, setRemaining] = useState(60);

  useEffect(() => {
    const lifetime = new AbortController();
    const stream = new AbortController();
    let ws: WebSocket | undefined;
    let connectionTimer = 0;
    let clock = 0;
    let jti: string | undefined;
    let deadline = 0;
    let exchanging = false;
    let finished = false;
    let usingStream = false;

    const stopTransport = () => {
      window.clearTimeout(connectionTimer);
      window.clearInterval(clock);
      stream.abort();
      if (ws) {
        ws.onopen = ws.onmessage = ws.onerror = ws.onclose = null;
        ws.close();
      }
    };
    const finish = (next: Phase) => {
      if (finished || lifetime.signal.aborted) return;
      finished = true;
      stopTransport();
      setQr(null);
      setPhase(next);
    };
    const tick = () => {
      const seconds = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
      setRemaining(seconds);
      if (seconds === 0) finish('expired');
    };
    const onMessage = (raw: string) => {
      if (finished || exchanging || lifetime.signal.aborted) return;
      const message = readMessage(raw);
      if (!message) return finish('malformed');
      if (message.type === 'EXPIRED') return finish('expired');
      if (message.type === 'ERROR') return finish('unavailable');
      if (message.type === 'CHALLENGE') {
        if (jti) return finish('malformed');
        jti = message.jti;
        deadline = Math.min(Date.parse(message.expiresAt), Date.now() + windowMs);
        window.clearTimeout(connectionTimer);
        if (deadline <= Date.now()) return finish('expired');
        tick();
        clock = window.setInterval(tick, 250);
        const payload = mobileQrPayload(message, deadline);
        void QRCode.toDataURL(payload, { width: 256, margin: 4, errorCorrectionLevel: 'M' }).then((src) => {
          if (finished || lifetime.signal.aborted || exchanging) return;
          setQr({ src, payload, code: message.matchCode, deadline });
          setPhase('waiting');
        }).catch(() => finish('malformed'));
        return;
      }
      if (!jti || jti !== message.jti) return finish('malformed');
      if (deadline <= Date.now()) return finish('expired');
      exchanging = true;
      stopTransport();
      setQr(null);
      setPhase('exchange');
      void exchangeTicket(message.ticket, clientLabel, lifetime.signal).catch(() => finish('rejected'));
    };
    const fallback = () => {
      if (lifetime.signal.aborted || finished || exchanging || usingStream) return;
      if (jti) return finish('unavailable');
      usingStream = true;
      window.clearTimeout(connectionTimer);
      if (ws) {
        ws.onopen = ws.onmessage = ws.onerror = ws.onclose = null;
        ws.close();
      }
      connectionTimer = window.setTimeout(() => finish('unavailable'), 8_000);
      void readEventStream(stream.signal, onMessage).catch(() => undefined).then(() => {
        if (!exchanging) finish('unavailable');
      });
    };

    const start = window.setTimeout(() => {
      setQr(null);
      setPhase('connecting');
      setRemaining(60);
      try {
        ws = new WebSocket(websocketUrl(challengePath));
        ws.onopen = () => ws?.send(JSON.stringify({
          type: 'HELLO', desktopFingerprint: clientLabel, targetClient: 'WEB',
        }));
        ws.onmessage = (event) => typeof event.data === 'string' ? onMessage(event.data) : finish('malformed');
        ws.onerror = fallback;
        ws.onclose = fallback;
        connectionTimer = window.setTimeout(fallback, 8_000);
      } catch {
        fallback();
      }
    }, 0);

    return () => {
      lifetime.abort();
      window.clearTimeout(start);
      stopTransport();
    };
  }, [attempt]);

  return { phase, qr, remaining };
}
