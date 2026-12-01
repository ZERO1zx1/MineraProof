"use client";

import { useEffect } from "react";

let prepared: Promise<void> | null = null;
async function prepare() {
  const registration = await navigator.serviceWorker.register("/passport-app-worker.js", { scope: "/" });
  // Migrate the old narrower scope. Do not touch any other application's worker.
  const legacyScope = new URL("/passport-app", location.origin).href;
  for (const other of await navigator.serviceWorker.getRegistrations()) {
    if (other.scope === legacyScope &&
        [other.active, other.waiting, other.installing].some((worker) => worker?.scriptURL === new URL("/passport-app-worker.js", location.origin).href)) {
      await other.unregister();
    }
  }
  await registration.update().catch(() => {});
}

export function PassportOfflinePreparation() {
  useEffect(() => {
    if (!window.isSecureContext || !("serviceWorker" in navigator)) return;
    prepared ??= prepare().catch(() => { prepared = null; });
  }, []);
  return null;
}
