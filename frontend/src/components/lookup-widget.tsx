"use client";

import { FormEvent, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { passportCode } from "@/lib/passport-code";

export function LookupWidget() {
  const [value, setValue] = useState("");
  const [error, setError] = useState("");
  const [scanning, setScanning] = useState(false);
  const video = useRef<HTMLVideoElement>(null);
  const stream = useRef<MediaStream | null>(null);
  const attempt = useRef(0);
  const router = useRouter();

  function submit(event: FormEvent) {
    event.preventDefault();
    const normalized = passportCode(value);
    if (!normalized) {
      setError("LOT-ID (MN-CU-2026-0001) эсвэл MV лиценз оруулна уу.");
      return;
    }
    setError("");
    router.push(`/passport/${encodeURIComponent(normalized)}`);
  }

  function closeScanner() {
    ++attempt.current;
    stream.current?.getTracks().forEach((track) => track.stop());
    stream.current = null;
    if (video.current) video.current.srcObject = null;
    setScanning(false);
  }

  useEffect(() => {
    return () => {
      attempt.current = attempt.current + 1;
      stream.current?.getTracks().forEach((track) => track.stop());
      stream.current = null;
    };
  }, []);

  async function scanQr() {
    const Detector = (
      window as typeof window & {
        BarcodeDetector?: new (options: { formats: string[] }) => {
          detect(
            source: CanvasImageSource,
          ): Promise<Array<{ rawValue: string }>>;
        };
      }
    ).BarcodeDetector;
    if (!Detector || !navigator.mediaDevices?.getUserMedia) {
      setError(
        "Энэ хөтөч камераар QR унших боломжгүй. Кодыг гараар оруулна уу.",
      );
      return;
    }
    if (scanning) return;
    const id = ++attempt.current;
    setError("");
    setScanning(true);
    try {
      const acquired = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: "environment" },
        audio: false,
      });
      if (id !== attempt.current || !video.current) {
        acquired.getTracks().forEach((track) => track.stop());
        return;
      }
      stream.current = acquired;
      const player = video.current;
      player.srcObject = acquired;
      await player.play();
      const detector = new Detector({ formats: ["qr_code"] });
      const deadline = Date.now() + 30_000;
      while (id === attempt.current && Date.now() < deadline) {
        const codes = await detector.detect(player);
        if (id !== attempt.current) return;
        if (codes[0]?.rawValue) {
          const raw = codes[0].rawValue;
          const parsed = URL.canParse(raw) ? new URL(raw) : null;
          const linked = parsed && ["http:", "https:"].includes(parsed.protocol)
            ? parsed.pathname.match(/^\/passport\/([^/]+)\/?$/)?.[1] : null;
          let code = passportCode(linked || raw);
          if (!code) {
            acquired.getTracks().forEach((track) => track.stop());
            try {
              const { checkSignedQr } = await import("@/lib/qr-passport");
              code = await checkSignedQr(raw, async (lot, revision) => {
                const response = await fetch(`/api/public/qr-trust/${lot}/${revision}`, {
                  cache: "no-store", signal: AbortSignal.timeout(7_000),
                });
                if (!response.ok) throw new Error("QR_TRUST");
                return response.json();
              });
            } catch {
              if (id === attempt.current) setError("QR баталгаажсангүй. Кодоо гараар оруулах эсвэл холболтоо шалгана уу.");
              return;
            }
          }
          if (id !== attempt.current) return;
          setValue(code);
          router.push(`/passport/${encodeURIComponent(code)}`);
          return;
        }
        await new Promise((resolve) => setTimeout(resolve, 150));
      }
      if (id === attempt.current) setError("QR унших хугацаа дууслаа.");
    } catch {
      if (id === attempt.current) setError("Камер нээх эсвэл QR унших боломжгүй байна. Кодоо гараар оруулна уу.");
    } finally {
      if (id === attempt.current) closeScanner();
    }
  }

  return (
    <form className="lookup" id="lookup" onSubmit={submit} noValidate>
      <label htmlFor="lot-code">Паспортын код</label>
      <div className="lookup-row">
        <input
          id="lot-code"
          value={value}
          onChange={(event) => setValue(event.target.value)}
          placeholder="MN-CU-2026-XXXX"
          autoComplete="off"
          spellCheck={false}
          aria-describedby="lookup-help"
        />
        <button className="button primary" type="submit">
          Шалгах →
        </button>
      </div>
      <p
        id="lookup-help"
        className={error ? "form-error" : "form-help"}
        aria-live="polite"
      >
        {error ||
          "Хайлт хийхэд нэвтрэх шаардлагагүй."}
      </p>
      <div className="inline-actions">
        <button type="button" className="text-button" onClick={scanQr} disabled={scanning}>
          ▣ QR камер уншуулах
        </button>
        <a className="text-button" href="/verify">
          ⌁ PDF тайлан шалгах
        </a>
      </div>
      <div className="scanner-sheet" hidden={!scanning} style={scanning ? undefined : { display: "none" }}>
          <video ref={video} muted playsInline aria-label="QR camera preview" />
          <button
            type="button"
            className="button secondary"
            onClick={closeScanner}
          >
            Цуцлах
          </button>
      </div>
    </form>
  );
}
