"use client";

import { FormEvent, useState } from "react";
import { useRouter } from "next/navigation";

export function BootstrapForm() {
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const router = useRouter();
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setMessage("");
    const form = new FormData(event.currentTarget);
    const response = await fetch("/api/session/bootstrap", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(Object.fromEntries(form)),
    }).catch(() => null);
    const body = await response
      ?.json()
      .catch(() => ({ code: "INVALID_RESPONSE" }));
    if (!response?.ok) {
      setMessage(body?.code || "BOOTSTRAP_FAILED");
      setBusy(false);
      return;
    }
    setMessage("Анхны SECURITY_ADMIN амжилттай үүслээ. Нэвтэрч болно.");
    setTimeout(() => router.push("/login"), 1200);
    setBusy(false);
  }
  return (
    <form className="panel form-stack" onSubmit={submit}>
      <div className="field">
        <label htmlFor="bootstrap_token">Bootstrap token</label>
        <input
          id="bootstrap_token"
          name="bootstrap_token"
          type="password"
          autoComplete="off"
          required
        />
      </div>
      <div className="field">
        <label htmlFor="email">Admin email</label>
        <input
          id="email"
          name="email"
          type="email"
          autoComplete="email"
          required
        />
      </div>
      <div className="field">
        <label htmlFor="phone_e164">Admin +976 phone</label>
        <input
          id="phone_e164"
          name="phone_e164"
          type="tel"
          pattern="\+976[0-9]{8}"
          required
        />
      </div>
      <div className="field">
        <label htmlFor="full_name">Нэр</label>
        <input id="full_name" name="full_name" autoComplete="name" required />
      </div>
      <div className="field">
        <label htmlFor="password">Нууц үг</label>
        <input
          id="password"
          name="password"
          type="password"
          minLength={12}
          autoComplete="new-password"
          required
        />
      </div>
      <button className="button primary" disabled={busy}>
        {busy ? "Үүсгэж байна…" : "Анхны админ үүсгэх"}
      </button>
      {message && (
        <div className="banner warning" role="status">
          {message}
        </div>
      )}
    </form>
  );
}
