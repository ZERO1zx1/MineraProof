"use client";

import { useEffect, useState } from "react";

interface InstallPrompt extends Event {
  prompt(): Promise<{ outcome: "accepted" | "dismissed" }>;
}

export function PassportInstall() {
  const [promptEvent, setPromptEvent] = useState<InstallPrompt | null>(null);
  const [installed, setInstalled] = useState(false);

  useEffect(() => {
    const media = window.matchMedia("(display-mode: standalone)");
    const update = () => setInstalled(media.matches);
    const installed = () => { setInstalled(true); setPromptEvent(null); };
    const intercept = (event: Event) => {
      event.preventDefault();
      setPromptEvent(event as InstallPrompt);
    };
    update();
    media.addEventListener("change", update);
    window.addEventListener("appinstalled", installed);
    window.addEventListener("beforeinstallprompt", intercept);
    if (window.isSecureContext && "serviceWorker" in navigator) {
      void navigator.serviceWorker.register("/passport-app-worker.js", { scope: "/passport-app" }).catch(() => {});
    }
    return () => {
      media.removeEventListener("change", update);
      window.removeEventListener("appinstalled", installed);
      window.removeEventListener("beforeinstallprompt", intercept);
    };
  }, []);

  if (installed) return null;
  return (
    <details className="panel app-install">
      <summary>Утасны үндсэн дэлгэцэд нэмэх</summary>
      {promptEvent ? (
        <button className="button primary" type="button" onClick={() => {
          setPromptEvent(null);
          void promptEvent.prompt().catch(() => {});
        }}>MineraProof суулгах</button>
      ) : (
        <p className="form-help">Android: Chrome-ийн цэснээс Install эсвэл Add to Home screen. iPhone: Safari → Share → Add to Home Screen. Камер болон PDF шалгалтад HTTPS хэрэгтэй.</p>
      )}
    </details>
  );
}
