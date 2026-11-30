"use client";

import { FormEvent, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";

export function LookupWidget() {
  const [value, setValue] = useState("");
  const [error, setError] = useState("");
  const [scanning, setScanning] = useState(false);
  const video = useRef<HTMLVideoElement>(null);
  const stream = useRef<MediaStream | null>(null);
  const router = useRouter();

  function submit(event: FormEvent) {
    event.preventDefault();
    const normalized = value.trim().toUpperCase().normalize("NFC");
    if (
      !/^MN-[A-Z]{2}-\d{4}-\d{4}$/.test(normalized) &&
      !/^MV-\d{4,}$/.test(normalized)
    ) {
      setError("LOT-ID (MN-CU-2026-0001) эсвэл MV лиценз оруулна уу.");
      return;
    }
    setError("");
    router.push(`/passport/${encodeURIComponent(normalized)}`);
  }

  useEffect(
    () => () => stream.current?.getTracks().forEach((track) => track.stop()),
    [],
  );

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
        "Энэ browser QR camera API дэмжихгүй байна. Android app эсвэл код оруулахыг ашиглана уу.",
      );
      return;
    }
    try {
      stream.current = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: "environment" },
        audio: false,
      });
      setScanning(true);
      requestAnimationFrame(async () => {
        if (!video.current || !stream.current) return;
        video.current.srcObject = stream.current;
        await video.current.play();
        const detector = new Detector({ formats: ["qr_code"] });
        const deadline = Date.now() + 30_000;
        while (stream.current && Date.now() < deadline) {
          const codes = await detector.detect(video.current);
          if (codes[0]?.rawValue) {
            const raw = codes[0].rawValue;
            const parsed = URL.canParse(raw) ? new URL(raw) : null;
            const code = (
              parsed?.pathname.split("/").filter(Boolean).at(-1) || raw
            )
              .toUpperCase()
              .normalize("NFC");
            stream.current.getTracks().forEach((track) => track.stop());
            stream.current = null;
            setScanning(false);
            setValue(code);
            if (/^MN-[A-Z]{2}-\d{4}-\d{4}$/.test(code))
              router.push(`/passport/${encodeURIComponent(code)}`);
            else setError("QR дотор хүчинтэй public LOT-ID алга.");
            return;
          }
          await new Promise((resolve) => setTimeout(resolve, 150));
        }
        stream.current?.getTracks().forEach((track) => track.stop());
        stream.current = null;
        setScanning(false);
        setError("QR унших хугацаа дууслаа.");
      });
    } catch {
      setScanning(false);
      setError("Камерын зөвшөөрөл олгогдоогүй.");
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
          "Production registry-ийн public passport endpoint-оос шууд шалгана."}
      </p>
      <div className="inline-actions">
        <button type="button" className="text-button" onClick={scanQr}>
          ▣ QR камер уншуулах
        </button>
        <a className="text-button" href="/verify">
          ⌁ 1-byte PDF tamper шалгах
        </a>
      </div>
      {scanning && (
        <div className="scanner-sheet">
          <video ref={video} muted playsInline aria-label="QR camera preview" />
          <button
            type="button"
            className="button secondary"
            onClick={() => {
              stream.current?.getTracks().forEach((track) => track.stop());
              stream.current = null;
              setScanning(false);
            }}
          >
            Цуцлах
          </button>
        </div>
      )}
    </form>
  );
}
