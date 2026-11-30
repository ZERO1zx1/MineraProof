"use client";

import Image from "next/image";
import qrcode from "qrcode-generator";
import { FormEvent, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import type { UserRole } from "@/types/passport";

const routes: Record<UserRole, string> = {
  MINE_OPERATOR: "/mine",
  DRIVER: "/driver",
  ENERGY_PROVIDER: "/energy",
  LAB_AUDITOR: "/lab",
  CUSTOMS_BUYER: "/buyer",
  SECURITY_ADMIN: "/admin",
};

export function LoginForm() {
  const [mode, setMode] = useState<"PASSWORD" | "OTP" | "REMOTE">("PASSWORD");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const [otpChallenge, setOtpChallenge] = useState("");
  const [turnstileToken, setTurnstileToken] = useState("");
  const [remoteQr, setRemoteQr] = useState("");
  const remoteSocket = useRef<WebSocket | null>(null);
  const router = useRouter();

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setMessage("");
    const form = new FormData(event.currentTarget);
    try {
      if (mode === "PASSWORD") {
        const result = await postSession("/api/session/login", {
          identifier: form.get("identifier"),
          password: form.get("password"),
        });
        router.push(roleRoute(result.role));
      } else if (!otpChallenge) {
        const result = await postSession("/api/session/otp/request", {
          target: form.get("target"),
          turnstile_token: form.get("turnstile_token"),
        });
        setOtpChallenge(result.challenge_id);
        setMessage("OTP код илгээгдлээ.");
      } else {
        const result = await postSession("/api/session/otp/verify", {
          challenge_id: otpChallenge,
          code_6digit: form.get("code_6digit"),
        });
        router.push(roleRoute(result.role));
      }
    } catch (error) {
      setMessage(
        error instanceof Error ? error.message : "Нэвтрэх үед алдаа гарлаа.",
      );
    } finally {
      setBusy(false);
    }
  }

  async function startRemote() {
    setBusy(true);
    setMessage("Desktop challenge эхлүүлж байна…");
    try {
      const keyPair = await crypto.subtle.generateKey(
        { name: "Ed25519" },
        true,
        ["sign", "verify"],
      );
      const publicKey = new Uint8Array(
        await crypto.subtle.exportKey("raw", keyPair.publicKey),
      );
      const base = (
        process.env.NEXT_PUBLIC_API_BASE_URL || "http://127.0.0.1:8080"
      ).replace(/\/$/, "");
      const ws = new WebSocket(
        `${base.replace(/^http/, "ws")}/api/v1/auth/remote-ws`,
      );
      remoteSocket.current = ws;
      ws.onmessage = async (event) => {
        const frame = JSON.parse(String(event.data));
        if (frame.type === "hello") {
          const payload = new TextEncoder().encode(
            JSON.stringify({ nonce: frame.nonce }),
          );
          const digest = new Uint8Array(
            await crypto.subtle.digest("SHA-256", payload),
          );
          const domain = new TextEncoder().encode("MineraProof-RemoteWS-v1:");
          const signingMessage = new Uint8Array(domain.length + digest.length);
          signingMessage.set(domain);
          signingMessage.set(digest, domain.length);
          const proof = new Uint8Array(
            await crypto.subtle.sign(
              "Ed25519",
              keyPair.privateKey,
              signingMessage,
            ),
          );
          ws.send(
            JSON.stringify({
              type: "init",
              desktop_pubkey: base64Url(publicKey),
              nonce_proof: base64Url(proof),
              desktop_os: navigator.userAgent,
            }),
          );
        } else if (frame.type === "pending_remote_init") {
          const qr = qrcode(0, "M");
          qr.addData(frame.qr_uri);
          qr.make();
          setRemoteQr(qr.createDataURL(6, 3));
          setBusy(false);
          setMessage(
            `Mobile app-аар QR approval хийнэ үү. Match code: ${frame.match_code}`,
          );
        } else if (frame.type === "pending_ticket") {
          const result = await postSession("/api/session/remote-login", {
            ticket: frame.ticket,
            fingerprint: frame.fingerprint,
          });
          router.push(roleRoute(result.role));
        }
      };
      ws.onerror = () => {
        setBusy(false);
        setMessage("Remote login холболт амжилтгүй.");
      };
      ws.onclose = (event) => {
        setBusy(false);
        if (event.code === 4003)
          setMessage("Remote challenge хугацаа дууслаа.");
      };
    } catch (error) {
      setBusy(false);
      setMessage(
        error instanceof Error
          ? error.message
          : "Remote login дэмжигдэхгүй байна.",
      );
    }
  }

  return (
    <div className="panel form-stack">
      <div className="segmented" style={{ flexDirection: "row" }}>
        {(["PASSWORD", "OTP", "REMOTE"] as const).map((item) => (
          <button
            key={item}
            aria-pressed={mode === item}
            onClick={() => setMode(item)}
            type="button"
          >
            {item}
          </button>
        ))}
      </div>
      {mode === "PASSWORD" && (
        <form className="form-stack" onSubmit={submit}>
          <div className="field">
            <label htmlFor="identifier">Gmail эсвэл +976 утас</label>
            <input
              id="identifier"
              name="identifier"
              autoComplete="username"
              required
            />
          </div>
          <div className="field">
            <label htmlFor="password">Нууц үг</label>
            <input
              id="password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              minLength={12}
            />
          </div>
          <button className="button primary" type="submit" disabled={busy}>
            {busy ? "Шалгаж байна…" : "Нэвтрэх"}
          </button>
        </form>
      )}
      {mode === "OTP" && (
        <form className="form-stack" onSubmit={submit}>
          <div className="field">
            <label htmlFor="otp-target">Gmail эсвэл +976 утас</label>
            <input
              id="otp-target"
              name="target"
              required
              disabled={Boolean(otpChallenge)}
            />
          </div>
          {!otpChallenge && (
            <>
              <Turnstile onToken={setTurnstileToken} />
              <input
                type="hidden"
                name="turnstile_token"
                value={turnstileToken}
              />
            </>
          )}{" "}
          {otpChallenge && (
            <div className="field">
              <label htmlFor="otp-code">6 оронтой код</label>
              <input
                id="otp-code"
                name="code_6digit"
                inputMode="numeric"
                pattern="[0-9]{6}"
                maxLength={6}
                className="mono"
                required
                autoComplete="one-time-code"
              />
            </div>
          )}
          <button
            className="button primary"
            type="submit"
            disabled={busy || (!otpChallenge && !turnstileToken)}
          >
            {busy ? "Шалгаж байна…" : otpChallenge ? "OTP батлах" : "OTP авах"}
          </button>
          <p className="form-help">
            5 минутын TTL · 3 оролдлого · 60 секунд resend cooldown
          </p>
        </form>
      )}
      {mode === "REMOTE" && (
        <div className="form-stack">
          <div
            className="data-card"
            style={{ textAlign: "center", padding: 36 }}
          >
            {remoteQr ? (
              <Image
                src={remoteQr}
                width={280}
                height={280}
                unoptimized
                alt="Mobile approval QR"
              />
            ) : (
              <strong className="mono" style={{ fontSize: 36 }}>
                60s
              </strong>
            )}
            <p>Ephemeral Ed25519 challenge үүсгээд Mobile App-аар батална.</p>
          </div>
          <button
            className="button primary"
            onClick={startRemote}
            disabled={busy}
            type="button"
          >
            {busy ? "Холбож байна…" : "Remote QR login эхлүүлэх"}
          </button>
        </div>
      )}
      {message && (
        <div className="banner warning" aria-live="polite">
          {message}
        </div>
      )}
    </div>
  );
}

type TurnstileApi = {
  render: (
    element: HTMLElement,
    options: {
      sitekey: string;
      callback: (token: string) => void;
      "expired-callback": () => void;
      theme: "dark";
    },
  ) => string;
};

function Turnstile({ onToken }: { onToken: (token: string) => void }) {
  const container = useRef<HTMLDivElement>(null);
  const rendered = useRef(false);
  const siteKey = process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY || "";
  useEffect(() => {
    if (!siteKey || rendered.current) return;
    const render = () => {
      const api = (window as typeof window & { turnstile?: TurnstileApi })
        .turnstile;
      if (!api || !container.current || rendered.current) return;
      api.render(container.current, {
        sitekey: siteKey,
        callback: onToken,
        "expired-callback": () => onToken(""),
        theme: "dark",
      });
      rendered.current = true;
    };
    const existing = document.querySelector<HTMLScriptElement>(
      "script[data-mineraproof-turnstile]",
    );
    if (existing) {
      existing.addEventListener("load", render, { once: true });
      render();
      return;
    }
    const script = document.createElement("script");
    script.src =
      "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
    script.async = true;
    script.defer = true;
    script.dataset.mineraproofTurnstile = "true";
    script.addEventListener("load", render, { once: true });
    document.head.appendChild(script);
  }, [onToken, siteKey]);
  if (!siteKey)
    return (
      <div className="banner warning">
        Turnstile site key тохируулаагүй байна.
      </div>
    );
  return <div ref={container} aria-label="Human verification" />;
}

async function postSession(path: string, body: Record<string, unknown>) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  const result = await response
    .json()
    .catch(() => ({ code: "INVALID_RESPONSE" }));
  if (!response.ok) throw new Error(result.code || "AUTH_FAILED");
  return result;
}

function base64Url(bytes: Uint8Array) {
  let binary = "";
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

function roleRoute(value: unknown) {
  if (typeof value !== "string" || !(value in routes))
    throw new Error("INVALID_ROLE");
  return routes[value as UserRole];
}
