"use client";

import { FormEvent, useEffect, useRef, useState } from "react";
import { checkSignedQr, type PublicQrTrust, type VerifiedQr } from "@/lib/qr-passport";
import { passportCode } from "@/lib/passport-code";
import type { PublicPassportDto } from "@/types/passport";
import { PublicFreshness } from "@/components/public-freshness";
import { passportStateLabel } from "@/lib/passport-state";

export function LookupWidget() {
  const [value, setValue] = useState("");
  const [error, setError] = useState("");
  const [phase, setPhase] = useState<"idle" | "opening" | "scanning" | "verifying">("idle");
  const video = useRef<HTMLVideoElement>(null);
  const attempt = useRef<{ cancel: () => void } | null>(null);
  const [scan, setScan] = useState<{ signed: VerifiedQr; current: Pick<PublicPassportDto, "effectiveRevision" | "status"> | null } | null>(null);
  const startButton = useRef<HTMLButtonElement>(null);

  function submit(event: FormEvent) {
    event.preventDefault();
    const normalized = passportCode(value);
    if (!normalized) {
      setError("LOT-ID (MN-CU-2026-0001) эсвэл MV лиценз оруулна уу.");
      return;
    }
    attempt.current?.cancel();
    setPhase("idle");
    setError("");
    // Use a document navigation so the service worker can show the offline page.
    // eslint-disable-next-line @next/next/no-location-assign-relative-destination
    window.location.assign(`/passport/${encodeURIComponent(normalized)}`);
  }

  useEffect(() => () => attempt.current?.cancel(), []);

  async function scanQr() {
    if (attempt.current) return;
    const Detector = (
      window as typeof window & {
        BarcodeDetector?: new (options: { formats: string[] }) => {
          detect(source: CanvasImageSource): Promise<Array<{ rawValue: string }>>;
        };
      }
    ).BarcodeDetector;
    if (!Detector || !navigator.mediaDevices?.getUserMedia) {
      setError("Энэ хөтөчөөр QR унших боломжгүй. Ачилтын кодоо гараар оруулна уу.");
      return;
    }
    let camera: MediaStream | undefined;
    let cancelled = false;
    const trust = new AbortController();
    const stopCamera = () => {
      camera?.getTracks().forEach((track) => track.stop());
      const player = video.current;
      if (player && player.srcObject === camera) player.srcObject = null;
    };
    const current = {
      cancel() {
        cancelled = true;
        trust.abort();
        stopCamera();
        if (attempt.current === current) attempt.current = null;
      },
    };
    attempt.current = current;
    setError("");
    setScan(null);
    setPhase("opening");
    try {
      camera = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" }, audio: false });
      const player = video.current;
      if (cancelled || !player) return;
      player.srcObject = camera;
      await player.play();
      if (cancelled) return;
      setPhase("scanning");
      const detector = new Detector({ formats: ["qr_code"] });
      const deadline = Date.now() + 30_000;
      while (!cancelled && Date.now() < deadline) {
        const codes = await detector.detect(player);
        if (cancelled) return;
        if (codes[0]) {
          stopCamera();
          setPhase("verifying");
          let signed: VerifiedQr;
          const requestSignal = AbortSignal.any([trust.signal, AbortSignal.timeout(12_000)]);
          try {
            signed = await checkSignedQr(codes[0].rawValue, async (lot, revision) => {
              const response = await fetch(`/api/public/qr-trust/${encodeURIComponent(lot)}/${revision}`, {
                cache: "no-store",
                signal: requestSignal,
              });
              if (!response.ok) throw new Error("QR_REGISTRY");
              return response.json() as Promise<PublicQrTrust>;
            });
          } catch (cause) {
            if (!cancelled) {
              setError(cause instanceof Error && cause.message === "QR_FORMAT"
                ? "Энэ нь MineraProof-ийн гарын үсэгтэй QR биш. Ачилтын кодоо гараар оруулж болно."
                : "QR-ийн гарын үсгийг бүртгэлээр баталж чадсангүй. Үүнийг баталгаатай гэж бүү үзээрэй.");
            }
            return;
          }
          if (cancelled) return;
          const current = await fetch(`/api/public/passport/${encodeURIComponent(signed.lot)}`, {
            cache: "no-store", signal: requestSignal,
          }).then(async (response) => {
            if (!response.ok) return null;
            const dto = await response.json() as PublicPassportDto;
            if (dto.lotCode !== signed.lot || !Number.isInteger(dto.effectiveRevision) || typeof dto.status !== "string") return null;
            return { effectiveRevision: dto.effectiveRevision, status: dto.status };
          }).catch(() => null);
          if (cancelled) return;
          setValue(signed.lot);
          setScan({ signed, current });
          return;
        }
        await new Promise((resolve) => setTimeout(resolve, 150));
      }
      if (!cancelled) setError("QR унших хугацаа дууслаа. Дахин оролдоно уу.");
    } catch (cause) {
      if (!cancelled) {
        setError(cause instanceof DOMException && cause.name === "NotAllowedError"
          ? "Камер ашиглах зөвшөөрөл олгоогүй. Зөвшөөрөх эсвэл кодоо гараар оруулна уу."
          : "Камераар QR уншиж чадсангүй. Кодоо гараар оруулж болно.");
      }
    } finally {
      stopCamera();
      if (attempt.current === current) {
        attempt.current = null;
        setPhase("idle");
      }
    }
  }

  return (
    <form className="lookup" id="lookup" onSubmit={submit} noValidate>
      <label htmlFor="lot-code">Паспортын код</label>
      <div className="lookup-row">
        <input
          id="lot-code"
          value={value}
          onChange={(event) => { setValue(event.target.value); setScan(null); }}
          placeholder="MN-CU-2026-XXXX"
          autoComplete="off"
          spellCheck={false}
          aria-describedby="lookup-help"
          aria-invalid={error ? true : undefined}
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
          "Бүртгэлийг нэвтрэхгүйгээр харна. QR нь биет лац, ачилтын агууламжийг батлахгүй."}
      </p>
      <div className="inline-actions">
        <button type="button" ref={startButton} className="text-button" onClick={scanQr} disabled={phase !== "idle"}>
          ▣ QR камер уншуулах
        </button>
        <a className="text-button" href="/verify">
          ⌁ PDF тайлан шалгах
        </a>
      </div>
      {scan && (
        <PublicFreshness key={`${scan.signed.lot}:${scan.signed.revision}`}>
        <section className="banner warning form-stack" aria-label="Уншуулсан QR-ийн мэдээлэл">
          <p role="status">QR-ийн гарын үсэг бүртгэлтэй таарлаа. Энэ нь биет лац, ачилтын агууламжийг батлахгүй.</p>
          <dl className="result-list">
            <div><dt>Уншуулсан QR</dt><dd>Rev.{scan.signed.revision} · {passportStateLabel(scan.signed.revisionState)}</dd></div>
            <div><dt>Бүртгэлийн одоогийн паспорт</dt><dd>{scan.current
              ? `Rev.${scan.current.effectiveRevision} · ${passportStateLabel(scan.current.status)}`
              : "Одоогийн төлөвийг уншиж чадсангүй."}</dd></div>
          </dl>
          {scan.current && scan.signed.revision !== scan.current.effectiveRevision &&
            <strong>Уншуулсан QR нь одоогийн хувилбар биш.</strong>}
          {scan.current && scan.current.status !== "ANCHORED_EFFECTIVE" &&
            <strong>Ачилтын одоогийн паспорт хүчинтэй гэж батлагдаагүй.</strong>}
          {!scan.current && <p>Гарын үсэг таарсан нь одоогийн хүчинтэй төлөвийг батлахгүй.</p>}
          <button type="submit" className="button secondary">Одоогийн паспортыг нээх</button>
        </section>
        </PublicFreshness>
      )}
      <div className="scanner-sheet" hidden={phase === "idle"} style={phase === "idle" ? { display: "none" } : undefined}>
          <video ref={video} muted playsInline aria-label="QR уншуулах камер" />
          <p role="status">{phase === "opening" ? "Камерын зөвшөөрөл хүлээж байна…" : phase === "verifying" ? "Гарын үсгийг бүртгэлээр шалгаж байна…" : "QR кодоо камерт тааруулна уу."}</p>
          <button
            type="button"
            className="button secondary"
            onClick={() => {
              attempt.current?.cancel();
              setPhase("idle");
              window.requestAnimationFrame(() => startButton.current?.focus());
            }}
          >
            Цуцлах
          </button>
      </div>
    </form>
  );
}
