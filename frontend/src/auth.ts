import { useEffect, useSyncExternalStore } from 'react';
import { api, getSession, signOut, subscribeSession } from './api';

export function useAuth() {
  return { session: useSyncExternalStore(subscribeSession, getSession, getSession), signOut };
}

export function useSessionMonitor() {
  const { session } = useAuth();
  const sessionId = session?.sessionId;

  useEffect(() => {
    if (!sessionId) return;
    const controller = new AbortController();
    let checking = false;
    const check = async () => {
      if (checking || document.visibilityState === 'hidden') return;
      checking = true;
      try {
        // The API checks revocation against the session row on every protected call.
        await api('/api/v1/sessions', { signal: controller.signal });
      } catch {
        // Auth failures are handled by the API client. Temporary outages can retry.
      } finally {
        checking = false;
      }
    };
    const timer = window.setInterval(check, 5_000);
    document.addEventListener('visibilitychange', check);
    window.addEventListener('focus', check);
    return () => {
      controller.abort();
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', check);
      window.removeEventListener('focus', check);
    };
  }, [sessionId]);
}
