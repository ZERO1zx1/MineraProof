"use client";

import Link from "next/link";
import {
  FormEvent,
  InputHTMLAttributes,
  ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { useRouter } from "next/navigation";
import { GpsRouteWorkbench } from "@/components/gps-route-workbench";
import { DriverTrack } from "@/components/driver-track";
import { AssayWorkbench } from "@/components/assay-workbench";
import { SampleCustody } from "@/components/sample-custody";
import { SignerSetup } from "@/components/signer-setup";
import { canDecideExport, exportReview, type ExportReview } from "@/lib/export-review";
import { signPayload } from "@/lib/browser-signer";
import { canonicalBytes, sha256, toHex } from "@/lib/crypto-jcs";

const portalData = {
  MINE_OPERATOR: {
    title: "Уурхайн оператор",
    scope: "lots:create · contract:create_sign",
  },
  DRIVER: {
    title: "Жолооч",
    scope: "gps:checkpoint_append · sync:offline_pull",
  },
  ENERGY_PROVIDER: {
    title: "Эрчим хүчний баталгаажуулагч",
    scope: "energy:irec_sign",
  },
  LAB_AUDITOR: { title: "Лабораторийн аудитор", scope: "assay:pdf_parse_sign" },
  CUSTOMS_BUYER: {
    title: "Гааль / Худалдан авагч",
    scope: "export_gate:decide · audit:export",
  },
  SECURITY_ADMIN: {
    title: "Аюулгүй байдлын админ",
    scope: "org:provision · did:key_rotate · users:assign · audit:verify",
  },
} as const;

type Role = keyof typeof portalData;
type Runner = (path: string, init?: RequestInit) => Promise<unknown>;
type Guard = (handler: (event: FormEvent<HTMLFormElement>) => Promise<unknown>) => (event: FormEvent<HTMLFormElement>) => Promise<void>;
const actions: Record<Role, string> = {
  MINE_OPERATOR: "Ачилт үүсгэж, гэрээ болон ажлын хариуцагчдыг тохируулна.",
  DRIVER: "Оноосон ачилтын замын мэдээлэл болон дээж хүлээлцэх бүртгэлийг харна.",
  ENERGY_PROVIDER: "Оноосон ачилтад эрчим хүчний баримт хавсаргана.",
  LAB_AUDITOR: "Дээж хүлээн авч, лабораторийн тайланг хянаж батална.",
  CUSTOMS_BUYER: "Гэрээний нөхцөл, тайлангийн хувилбар болон экспортын шийдвэрийг хянана.",
  SECURITY_ADMIN: "Байгууллага, хэрэглэгч ба түлхүүрийг удирдаж, бүртгэлийг шалгана.",
};
type LotSummary = {
  id: string;
  lot_code: string;
  mv_license: string;
  status: string;
  latest_revision: number;
  effective_revision: number;
};

export function RolePortal({ role, userId }: { role: Role; userId?: string }) {
  const data = portalData[role];
  const [lotId, setLotId] = useState("");
  const [result, setResult] = useState<unknown>(null);
  const [lots, setLots] = useState<LotSummary[]>([]);
  const [running, setRunning] = useState(false);
  const [preparing, setPreparing] = useState(false);
  const [lotPhase, setLotPhase] = useState<"loading" | "ready" | "error">("loading");
  const guardLock = useRef(false);
  const busy = running || preparing;
  const router = useRouter();

  async function run(path: string, init: RequestInit = {}) {
    setRunning(true);
    try {
      const response = await fetch(`/api/backend/${path}`, {
        ...init,
        cache: "no-store",
      });
      const body = await response
        .json()
        .catch(() => ({ code: "INVALID_RESPONSE" }));
      setResult(body);
      if (response.status === 401) {
        router.push("/login");
        throw new Error("SESSION_EXPIRED");
      }
      if (!response.ok) throw new Error(body.code || "REQUEST_FAILED");
      return body;
    } catch (error) {
      setResult({
        code: error instanceof Error ? error.message : "REQUEST_FAILED",
      });
      return null;
    } finally {
      setRunning(false);
    }
  }

  const guard: Guard = (handler) => async (event) => {
    event.preventDefault();
    if (guardLock.current || busy) return;
    guardLock.current = true;
    setPreparing(true);
    try {
      await handler(event);
    } catch (cause) {
      setResult({ code: cause instanceof Error ? cause.message : "ACTION_PREPARATION_FAILED" });
    } finally {
      setPreparing(false);
      guardLock.current = false;
    }
  };

  const loadLots = useCallback(async (signal?: AbortSignal) => {
    setLotPhase("loading");
    try {
      const response = await fetch("/api/backend/lots", { cache: "no-store", signal });
      if (signal?.aborted) return;
      if (response.status === 401) { router.push("/login"); return; }
      if (!response.ok) throw new Error("LOTS_UNAVAILABLE");
      const body = await response.json() as { items?: LotSummary[] };
      if (signal?.aborted) return;
      if (!Array.isArray(body.items)) throw new Error("LOTS_UNAVAILABLE");
      const currentLots = body.items;
      setLots(currentLots);
      setLotId((current) => currentLots.some(({ id }) => id === current) ? current : "");
      setLotPhase("ready");
    } catch {
      if (!signal?.aborted) setLotPhase("error");
    }
  }, [router]);

  function selectCreatedLot(lot: LotSummary) {
    setLots((current) => [lot, ...current.filter(({ id }) => id !== lot.id)]);
    setLotId(lot.id);
    setLotPhase("ready");
  }

  useEffect(() => {
    const controller = new AbortController();
    const start = window.setTimeout(() => void loadLots(controller.signal), 0);
    return () => { window.clearTimeout(start); controller.abort(); };
  }, [loadLots]);

  async function logout() {
    try {
      const response = await fetch("/api/session/logout", { method: "POST" });
      if (!response.ok) throw new Error("LOGOUT_FAILED");
      router.replace("/login");
      router.refresh();
    } catch {
      setResult({ code: "LOGOUT_FAILED" });
    }
  }

  return (
    <div className="page-shell">
      <header className="page-header">
        <span className="eyebrow">{role}</span>
        <h1>{data.title}</h1>
        <p>{actions[role]}</p>
      </header>
      <SignerSetup compact />
      <section className="panel form-stack" aria-label="Ачилт сонгох">
        <div className="field">
          <label htmlFor="active-lot">Идэвхтэй ачилт</label>
          <select
            id="active-lot"
            value={lotId}
            disabled={busy || lotPhase === "loading"}
            onChange={(event) => { setLotId(event.target.value); setResult(null); }}
          >
            <option value="">Ачилт сонгоно уу</option>
            {lots.map((lot) => (
              <option value={lot.id} key={lot.id}>
                {lot.lot_code} · {lot.status} · rev {lot.effective_revision}/
                {lot.latest_revision}
              </option>
            ))}
          </select>
        </div>
        {lotPhase === "loading" && <p role="status">Ачилтын жагсаалт уншиж байна…</p>}
        {lotPhase === "error" && <p className="banner warning" role="alert">Ачилтын жагсаалтыг уншиж чадсангүй. Жагсаалтаа шинэчилнэ үү.</p>}
        {lotPhase === "ready" && !lots.length && <p role="status">{role === "MINE_OPERATOR" ? "Ачилт бүртгэгдээгүй. Доороос шинэ ачилт үүсгэнэ үү." : "Танд харагдах ачилт одоогоор алга. Хариуцагч оноосон эсэхийг шалгана уу."}</p>}
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
          <button
            className="button secondary"
            disabled={busy || lotPhase === "loading"}
            onClick={() => void loadLots()}
          >
            Жагсаалт шинэчлэх
          </button>
          <button
            className="button secondary"
            disabled={!lotId || busy}
            onClick={() => run(`lots/${lotId}`)}
          >
            Ачилт харах
          </button>
          <button
            className="button secondary"
            disabled={!lotId || busy}
            onClick={() => run(`lots/${lotId}/contract`)}
          >
            Гэрээ харах
          </button>
          <button
            className="button secondary"
            disabled={!lotId || busy}
            onClick={() => run(`lots/${lotId}/messages`)}
          >
            Зурвасууд
          </button>
        </div>
      </section>
      {!!lotId && (role === "MINE_OPERATOR" || role === "DRIVER") && (
        <section key={lotId} className="form-stack" aria-label="Ачилтын маршрут">
          <GpsRouteWorkbench lotId={lotId} isOperator={role === "MINE_OPERATOR"} run={run} busy={busy} />
          <DriverTrack lotId={lotId} />
        </section>
      )}
      {userId && lotId && (role === "MINE_OPERATOR" || role === "DRIVER" || role === "LAB_AUDITOR") && (
        <SampleCustody key={lotId} lotId={lotId} userId={userId} role={role} run={run} busy={busy} />
      )}
      <div className="data-grid" style={{ marginTop: 20 }}>
        {role === "MINE_OPERATOR" && (
          <MineWorkbench
            lotId={lotId}
            selectCreatedLot={selectCreatedLot}
            guard={guard}
            run={run}
            busy={busy}
          />
        )}
        {role === "DRIVER" && (
          <DriverWorkbench lotId={lotId} run={run} busy={busy} />
        )}
        {role === "ENERGY_PROVIDER" && (
          <EnergyWorkbench lotId={lotId} run={run} busy={busy} guard={guard} />
        )}
        {role === "LAB_AUDITOR" && (
          <AssayWorkbench key={lotId} lotId={lotId} run={run} busy={busy} />
        )}
        {role === "CUSTOMS_BUYER" && (
          <BuyerWorkbench key={lotId} lotId={lotId} run={run} busy={busy} guard={guard} />
        )}
        {["MINE_OPERATOR", "LAB_AUDITOR", "CUSTOMS_BUYER"].includes(role) && (
          <Card title="Нийцлийн лавлах">
            <form
              className="form-stack"
              onSubmit={(event) => {
                event.preventDefault();
                const question = new FormData(event.currentTarget).get("compliance_question");
                if (lotId) void run(`lots/${lotId}/compliance-question`, jsonRequest({ question }));
              }}
            >
              <label htmlFor="compliance_question">Сонгосон багцын талаар асуух</label>
              <textarea id="compliance_question" name="compliance_question" rows={3} required minLength={3} maxLength={2000} />
              <button className="button primary" disabled={!lotId || busy}>Эх сурвалжаас хайх</button>
            </form>
          </Card>
        )}
        {role === "SECURITY_ADMIN" && <AdminWorkbench run={run} busy={busy} guard={guard} />}
      </div>
      <section className="panel" style={{ marginTop: 20 }}>
        <span className="eyebrow">ҮЙЛДЛИЙН ХАРИУ</span>
        {busy ? <p role="status">Үйлдлийг боловсруулж байна…</p> : <HumanResult result={result} />}
      </section>
      <div
        style={{ marginTop: 24, display: "flex", gap: 10, flexWrap: "wrap" }}
      >
        <Link className="button secondary" href="/verify">
          PDF шалгах
        </Link>
        <Link className="button secondary" href="/">
          Нийтийн нүүр
        </Link>
        <button className="button secondary" onClick={logout}>
          Гарах
        </button>
      </div>
    </div>
  );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
  return (
    <article className="data-card">
      <strong>{title}</strong>
      {children}
    </article>
  );
}

function HumanResult({ result }: { result: unknown }) {
  if (result === null) return <p>Үйлдэл сонгоно уу.</p>;
  if (typeof result !== "object") return <p>{String(result)}</p>;
  const record = result as Record<string, unknown>;
  if (record.decision_authority === false && Array.isArray(record.citations)) {
    const citations = record.citations as { title: string; page_number: number | null }[];
    return (
      <div className="form-stack" role="status">
        {record.status === "GROUNDED" && typeof record.answer === "string" ? (
          <>
            <p style={{ whiteSpace: "pre-wrap" }}>{record.answer}</p>
            <strong>Эх сурвалж</strong>
            <ul>
              {citations.map((citation, index) => (
                <li key={index}>{citation.title}{citation.page_number === null ? "" : ` · хуудас ${citation.page_number}`}</li>
              ))}
            </ul>
            <p className="muted">Экспортын шийдвэрийг эрх бүхий хэрэглэгч баталгаажуулна.</p>
          </>
        ) : <p>Эх сурвалжаас хариулах хангалттай баримт олдсонгүй.</p>}
      </div>
    );
  }
  const code = typeof record.code === "string" ? record.code : null;
  const items = Array.isArray(record.items) ? record.items : null;
  return (
    <div className="form-stack" role="status">
      <div className={`banner ${code ? "warning" : "success"}`}>
        {code ? resultError(code) : "Амжилттай боловсрууллаа"}
      </div>
      {items ? (
        <div className="form-stack">
          {items.length === 0 ? (
            <p>Бүртгэл олдсонгүй.</p>
          ) : (
            items.map((item, index) => (
              <ResultRecord key={index} value={item} />
            ))
          )}
        </div>
      ) : (
        <ResultRecord value={record} />
      )}
      <details>
        <summary>Техникийн баримт / EPCIS</summary>
        <pre
          className="mono"
          style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
        >
          {JSON.stringify(result, null, 2)}
        </pre>
      </details>
    </div>
  );
}

function ResultRecord({ value }: { value: unknown }) {
  if (!value || typeof value !== "object") return <p>{String(value)}</p>;
  const entries = Object.entries(value as Record<string, unknown>)
    .filter(
      ([key, item]) =>
        key !== "code" &&
        key !== "items" &&
        item !== null &&
        typeof item !== "object",
    )
    .slice(0, 12);
  return (
    <dl className="result-list">
      {entries.map(([key, item]) => (
        <div key={key}>
          <dt>{humanLabel(key)}</dt>
          <dd>{humanValue(item)}</dd>
        </div>
      ))}
    </dl>
  );
}

function resultError(code: string) {
  const messages: Record<string, string> = {
    SIGNING_KEY_NOT_INITIALIZED: "Гарын үсгийн түлхүүр бэлэн биш байна. Төхөөрөмжийн түлхүүрээ шалгана уу.",
    SIGNATURE_INVALID: "Гарын үсэг бүртгэлтэй түлхүүртэй таарахгүй байна.",
    INVALID_CONCESSION_GEOJSON: "Тусгай зөвшөөрлийн талбайн GeoJSON буруу байна.",
    INVALID_CONTRACT_TERMS_JSON: "Гэрээний нөхцөл зөв JSON биш байна.",
    LOGOUT_FAILED: "Гарч чадсангүй. Дахин оролдоно уу.",
    API_UPSTREAM_UNAVAILABLE: "Сервертэй холбогдсонгүй. Түр хүлээгээд дахин оролдоно уу.",
    CONTRACT_NOT_FOUND: "Энэ ачилтад гэрээ бүртгээгүй байна.",
  };
  return messages[code] ?? `Үйлдэл амжилтгүй (${code}).`;
}

function humanLabel(value: string) {
  return value
    .replaceAll("_", " ")
    .toLowerCase()
    .replace(/(^|\s)\p{L}/gu, (letter) => letter.toUpperCase());
}

function humanValue(value: unknown) {
  if (typeof value === "boolean") return value ? "Тийм" : "Үгүй";
  return String(value);
}

function MineWorkbench({
  lotId,
  selectCreatedLot,
  guard,
  run,
  busy,
}: {
  lotId: string;
  selectCreatedLot: (lot: LotSummary) => void;
  guard: Guard;
  run: Runner;
  busy: boolean;
}) {
  async function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const lotCode = String(form.get("lot_code")).trim().toUpperCase();
    const mvLicense = String(form.get("mv_license")).trim().toUpperCase();
    const net = String(form.get("net_weight_t")).trim();
    const seal =
      String(form.get("seal_uid_ntag424") || "")
        .trim()
        .toUpperCase() || null;
    let concessionGeoJson: unknown;
    try {
      concessionGeoJson = JSON.parse(String(form.get("concession_geojson")));
    } catch {
      throw new Error("INVALID_CONCESSION_GEOJSON");
    }
    const payload = {
      lot_code: lotCode,
      mv_license: mvLicense,
      net_weight_t: net,
      seal_uid_ntag424: seal,
      concession_geojson: concessionGeoJson,
    };
    const result = await run(
      "lots",
      jsonRequest(
        {
          ...payload,
          jcs_payload: payload,
          mine_sig: await signPayload(payload),
        },
        { "idempotency-key": crypto.randomUUID() },
      ),
    );
    if (result && typeof result === "object" && "lot_id" in result && typeof result.lot_id === "string")
      selectCreatedLot({ id: result.lot_id, lot_code: lotCode, mv_license: mvLicense, status: "QUEUED_FOR_ANCHOR", effective_revision: 0, latest_revision: 0 });
  }
  async function contract(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const contractRef = String(form.get("contract_ref_code")).trim();
    const buyerOrgId = String(form.get("buyer_org_id")).trim();
    let terms: unknown;
    try {
      terms = JSON.parse(String(form.get("terms")));
    } catch {
      throw new Error("INVALID_CONTRACT_TERMS_JSON");
    }
    const termsBytes = canonicalBytes(terms);
    const termsHash = toHex(await sha256(termsBytes));
    const signaturePayload = {
      lot_id: lotId,
      contract_ref_code: contractRef,
      buyer_org_id: buyerOrgId,
      terms_jcs_sha256: termsHash,
    };
    await run(
      `lots/${lotId}/contract`,
      jsonRequest({
        contract_ref_code: contractRef,
        buyer_org_id: buyerOrgId,
        terms_enc: bytesToBase64(termsBytes),
        terms_jcs_sha256: termsHash,
        milestones: [
          { milestone_code: "LOT_SEALED", assigned_role: "MINE_OPERATOR" },
          { milestone_code: "GPS_TRANSIT_VERIFIED", assigned_role: "DRIVER" },
          { milestone_code: "IREC_ATTACHED", assigned_role: "ENERGY_PROVIDER" },
          { milestone_code: "ASSAY_SIGNED", assigned_role: "LAB_AUDITOR" },
          {
            milestone_code: "EXPORT_GATE_CLEARED",
            assigned_role: "CUSTOMS_BUYER",
          },
        ],
        party_sig: await signPayload(signaturePayload),
      }),
    );
  }
  async function assign(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const payload = {
      lot_id: lotId,
      driver_user_id: String(form.get("driver_user_id")),
    };
    await run(
      `lots/${lotId}/assign-driver`,
      jsonRequest({
        driver_user_id: payload.driver_user_id,
        assign_sig: await signPayload(payload),
      }),
    );
  }
  async function assignEvidence(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const payload = {
      lot_id: lotId,
      milestone_code: String(form.get("milestone_code")),
      assigned_user_id: String(form.get("assignee_id")).trim(),
    };
    return run(`lots/${lotId}/assign-evidence`, jsonRequest({
      ...payload,
      assign_sig: await signPayload(payload),
    }));
  }
  return (
    <>
      <Card title="Шинэ багц">
        <form className="form-stack" onSubmit={guard(create)}>
          <Field
            name="lot_code"
            label="Lot code"
            placeholder="MN-CU-2026-0001"
            pattern="MN-[A-Za-z]{2}-[0-9]{4}-[0-9]{4}"
          />
          <Field name="mv_license" label="MV license" placeholder="MV-123456" />
          <Field
            name="net_weight_t"
            label="Цэвэр жин (тонн)"
            placeholder="22.350"
            inputMode="decimal"
            pattern={String.raw`(?:[1-9][0-9]*(?:\.[0-9]{1,3})?|0\.(?=[0-9]{0,2}[1-9])[0-9]{1,3})`}
            title="Тэгээс их тоо, аравтын бутархай 3 хүртэл оронтой"
          />
          <Field name="seal_uid_ntag424" label="NTAG UID" required={false} />
          <div className="field">
            <label htmlFor="concession_geojson">
              Тусгай зөвшөөрлийн Polygon/MultiPolygon GeoJSON
            </label>
            <textarea
              id="concession_geojson"
              name="concession_geojson"
              rows={8}
              className="mono"
              required
              placeholder='{"type":"Polygon","coordinates":[...]}'
            />
          </div>
          <button className="button primary" disabled={busy}>
            Гарын үсэг зурж үүсгэх
          </button>
        </form>
      </Card>
      <Card title="Гэрээ">
        <form className="form-stack" onSubmit={guard(contract)}>
          <Field name="contract_ref_code" label="Contract ref" />
          <Field name="buyer_org_id" label="Buyer org UUID" />
          <div className="field">
            <label htmlFor="terms">Гэрээний нөхцөл (JSON)</label>
            <textarea
              id="terms"
              name="terms"
              rows={7}
              className="mono"
              required
              placeholder='{"currency":"USD","incoterms":"DAP","price":0}'
            />
          </div>
          <p className="muted">
            JCS hash болон Ed25519 signature автоматаар үүснэ; сервер дээр
            AES-256-GCM-ээр шифрлэгдэнэ.
          </p>
          <button className="button primary" disabled={!lotId || busy}>
            Гарын үсэг зурж гэрээ үүсгэх
          </button>
        </form>
      </Card>
      <Card title="Нотлох баримт хариуцах хүн">
        <form className="form-stack" onSubmit={guard(assignEvidence)}>
          <label htmlFor="milestone-code">Баримтын төрөл</label>
          <select id="milestone-code" name="milestone_code">
            <option value="ASSAY_SIGNED">Лабораторийн тайлан</option>
            <option value="IREC_ATTACHED">Эрчим хүчний баталгаа</option>
          </select>
          <Field name="assignee_id" label="Хэрэглэгчийн UUID (админаас авна)" />
          <button className="button primary" disabled={!lotId || busy}>Гарын үсэг зурж оноох</button>
        </form>
      </Card>
      <Card title="Жолооч оноох">
        <form className="form-stack" onSubmit={guard(assign)}>
          <Field name="driver_user_id" label="Driver user UUID" />
          <button className="button primary" disabled={!lotId || busy}>
            Гарын үсэг зурж оноох
          </button>
        </form>
      </Card>
    </>
  );
}

function DriverWorkbench({
  lotId,
  run,
  busy,
}: {
  lotId: string;
  run: Runner;
  busy: boolean;
}) {
  async function message(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await run(
      `lots/${lotId}/messages`,
      jsonRequest({
        body: form.get("body"),
        client_idempotency_key: crypto.randomUUID(),
      }),
    );
  }
  return (
    <>
      <Card title="Offline delta">
        <button
          className="button primary"
          disabled={busy}
          onClick={() => run("sync/pull?since_seq=0")}
        >
          Sync pull
        </button>
      </Card>
      <Card title="Lot message">
        <form className="form-stack" onSubmit={message}>
          <Field name="body" label="Message" />
          <button className="button primary" disabled={!lotId || busy}>
            Илгээх
          </button>
        </form>
      </Card>
    </>
  );
}

function EnergyWorkbench({
  lotId,
  run,
  busy,
  guard,
}: {
  lotId: string;
  run: Runner;
  busy: boolean;
  guard: Guard;
}) {
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const payload = {
      event: "IREC_ATTACHED",
      lot_id: lotId,
      irec_cert_id: String(form.get("irec_cert_id")),
      mwh_redeemed: String(form.get("mwh_redeemed")),
      scope2_tco2_per_t: String(form.get("scope2_tco2_per_t")),
    };
    await run(
      `lots/${lotId}/energy`,
      jsonRequest({
        irec_cert_id: payload.irec_cert_id,
        mwh_redeemed: payload.mwh_redeemed,
        scope2_tco2_per_t: payload.scope2_tco2_per_t,
        energy_sig: await signPayload(payload),
      }),
    );
  }
  return (
    <Card title="I-REC attachment">
      <form className="form-stack" onSubmit={guard(submit)}>
        <Field name="irec_cert_id" label="I-REC certificate" />
        <Field
          name="mwh_redeemed"
          label="MWh redeemed"
          placeholder="5.250"
          type="number"
          step="0.001"
          min="0.001"
        />
        <Field
          name="scope2_tco2_per_t"
          label="Scope 2 tCO₂/t"
          placeholder="0.125"
          type="number"
          step="0.001"
          min="0"
        />
        <button className="button primary" disabled={!lotId || busy}>
          Гарын үсэг зурж revision илгээх
        </button>
      </form>
    </Card>
  );
}

function BuyerWorkbench({
  lotId,
  run,
  busy,
  guard,
}: {
  lotId: string;
  run: Runner;
  busy: boolean;
  guard: Guard;
}) {
  type Contract = {
    contract_ref_code: string;
    buyer_org_id: string;
    terms_jcs_sha256: string;
    status: string;
    terms: Record<string, unknown>;
  };
  const [contract, setContract] = useState<Contract | null>(null);
  const [contractError, setContractError] = useState("");
  const [review, setReview] = useState<ExportReview | null>(null);
  const [gateError, setGateError] = useState("");
  const [gateNotice, setGateNotice] = useState("");
  const [signingGate, setSigningGate] = useState(false);
  async function loadReview() {
    setReview(null);
    setGateError("");
    setGateNotice("");
    const value = await run(`lots/${lotId}/export-gate`);
    if (!value || typeof value !== "object") return;
    const candidate = exportReview(value);
    if (!candidate) {
      setGateError("Шийдвэрт холбох PDF болон хувилбарын баталгаатай бүртгэл алга.");
      return;
    }
    setReview(candidate);
  }
  async function gate(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!review || signingGate) return;
    const form = new FormData(event.currentTarget);
    const decision = String(form.get("decision"));
    if (!canDecideExport(review, decision)) {
      setGateError("Маргаантай тайланг зөвшөөрөх боломжгүй.");
      return;
    }
    const payload = {
      event: "EXPORT_GATE_DECISION_V2",
      lot_id: lotId,
      expected_revision: review.effective_revision,
      expected_revision_sha256: review.revision_sha256,
      expected_assay_sha256: review.assay_sha256,
      decision,
      reason_code: String(form.get("reason_code")),
      note: String(form.get("note") || "") || null,
    };
    setSigningGate(true);
    setGateError("");
    setGateNotice("");
    try {
      const response = await run(`lots/${lotId}/export-gate`, jsonRequest({
        ...payload,
        buyer_sig: await signPayload(payload),
      }));
      setReview(null);
      if (!response) setGateError("Шийдвэр батлагдаагүй. Доорх үр дүнг шалгаад, хувилбарыг дахин уншина уу.");
      else if (payload.decision === "BLOCK") {
        const anchor = (response as { revocation_anchor_status?: string }).revocation_anchor_status;
        setGateNotice(anchor === "LOCAL_ONLY"
          ? "Зөвхөн жишээ орчинд хүчингүй болгосон. Блокчэйнд илгээгээгүй."
          : anchor === "QUEUED"
            ? "Паспорт бүртгэлд хүчингүй болсон. Блокчэйний баталгааг хүлээж байна."
            : "Хориглосон шийдвэр бүртгэгдсэн. Блокчэйний баталгааг нийтийн паспортоос тусад нь шалгана уу.");
      }
    } catch {
      setGateError("Гарын үсэг үүсгэж чадсангүй. Энэ хөтөчийн түлхүүрээ шалгана уу.");
    } finally {
      setSigningGate(false);
    }
  }
  async function loadContract() {
    setContract(null);
    setContractError("");
    const value = await run(`lots/${lotId}/contract`);
    const row = value as Partial<Contract> | null;
    if (!row || typeof row.contract_ref_code !== "string" || typeof row.buyer_org_id !== "string" ||
        typeof row.terms_jcs_sha256 !== "string" || !row.terms || typeof row.terms !== "object" ||
        Array.isArray(row.terms)) {
      setContractError("Хянах гэрээний нөхцөлийг уншиж чадсангүй. Ачилтаа шалгаад дахин оролдоно уу.");
      return;
    }
    setContract(row as Contract);
  }
  async function signContract(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!contract || contract.status !== "DRAFT") return;
    const payload = {
      lot_id: lotId,
      contract_ref_code: contract.contract_ref_code,
      buyer_org_id: contract.buyer_org_id,
      terms_jcs_sha256: contract.terms_jcs_sha256,
    };
    const signed = await run(
      `lots/${lotId}/contract/buyer-sign`,
      jsonRequest({ buyer_sig: await signPayload(payload) }),
    );
    if (signed) setContract({ ...contract, status: "ACTIVE" });
    else {
      setContract(null);
      setContractError("Гэрээг баталж чадсангүй. Дахин нээж нөхцөлийг шалгана уу.");
    }
  }
  async function downloadDossier() {
    const value = await run(`audit/export/${lotId}`);
    if (!value || typeof value !== "object" || !("bundle" in value)) return;
    const url = URL.createObjectURL(new Blob([JSON.stringify(value, null, 2)], { type: "application/json" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = `MineraProof-${lotId}.json`;
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 30_000);
  }
  return (
    <>
      <Card title="Гэрээ хянаж батлах">
        <div className="form-stack">
          <button className="button secondary" type="button" disabled={!lotId || busy} onClick={loadContract}>
            Гэрээний нөхцөл харах
          </button>
          {contractError && <p className="banner warning" role="alert">{contractError}</p>}
          {contract && (
            <form className="form-stack" onSubmit={guard(signContract)}>
              <p>Гэрээний дугаар: <strong>{contract.contract_ref_code}</strong></p>
              <dl className="result-list">
                {Object.entries(contract.terms).map(([key, value]) => (
                  <div key={key}><dt>{humanLabel(key)}</dt><dd>{typeof value === "object" ? JSON.stringify(value) : String(value)}</dd></div>
                ))}
              </dl>
              {contract.status === "DRAFT" ? (
                <>
                  <label><input type="checkbox" required /> Гэрээний нөхцөлийг уншиж шалгасан.</label>
                  <button className="button primary" disabled={!lotId || busy}>Гарын үсгээр батлах</button>
                </>
              ) : <p role="status">{contract.status === "ACTIVE" ? "Гэрээ хүчинтэй." : "Гэрээг энэ төлөвт батлах боломжгүй."}</p>}
            </form>
          )}
        </div>
      </Card>
      <Card title="Экспортын шийдвэр">
        <button type="button" className="button secondary" onClick={loadReview} disabled={!lotId || busy || signingGate}>
          Батлах тайлангийн хувилбарыг харах
        </button>
        {review && (
          <dl>
            <dt>Шалгаж буй хувилбар</dt><dd>Rev.{review.effective_revision}</dd>
            <dt>PDF-ийн SHA-256</dt><dd className="mono" style={{ overflowWrap: "anywhere" }}>{review.assay_sha256}</dd>
            <dt>Бүртгэлийн SHA-256</dt><dd className="mono" style={{ overflowWrap: "anywhere" }}>{review.revision_sha256}</dd>
          </dl>
        )}
        {gateNotice && <p className="banner warning" role="status">{gateNotice}</p>}
        {gateError && <p className="banner warning" role="alert">{gateError}</p>}
        {review?.status === "DISPUTED" && <p className="banner warning" role="status">
          Энэ ачилт маргаантай. Зөвхөн дээрх тайлангийн яг энэ хувилбарыг хориглож болно.
        </p>}
        <form key={review ? `${review.effective_revision}:${review.revision_sha256}:${review.status}` : "no-review"} className="form-stack" onSubmit={guard(gate)}>
          <div className="field">
            <label htmlFor="decision">Шийдвэр</label>
            <select id="decision" name="decision" required defaultValue="">
              <option value="" disabled>Шийдвэр сонгоно уу</option>
              <option value="APPROVE" disabled={review?.status !== "ANCHORED_EFFECTIVE"}>Зөвшөөрөх</option>
              <option value="HOLD" disabled={review?.status !== "ANCHORED_EFFECTIVE"}>Түр хойшлуулах</option>
              <option value="BLOCK">Хориглох</option>
            </select>
          </div>
          <Field name="reason_code" label="Шалтгааны код" />
          <Field name="note" label="Тайлбар" required={false} />
          <button className="button primary" disabled={!lotId || busy || signingGate || !review}>
            Гарын үсэг зурж шийдвэрлэх
          </button>
        </form>
      </Card>
      <Card title="Аудитын баримт">
        <button
          className="button primary"
          type="button"
          disabled={!lotId || busy}
          onClick={downloadDossier}
        >
          Баримтыг JSON файлаар татах
        </button>
      </Card>
    </>
  );
}

function AdminWorkbench({ run, busy, guard }: { run: Runner; busy: boolean; guard: Guard }) {
  async function createOrganization(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await run(
      "admin/organizations",
      jsonRequest({
        did: form.get("did"),
        name: form.get("name"),
        org_type: form.get("org_type"),
        mrpam_reg_no: form.get("mrpam_reg_no") || null,
        accreditation_id: form.get("accreditation_id") || null,
        active_pubkey_ed25519: form.get("active_pubkey_ed25519"),
      }),
    );
  }
  async function createUser(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await run(
      "admin/users",
      jsonRequest({
        org_id: form.get("org_id") || null,
        email: form.get("email") || null,
        phone_e164: form.get("phone_e164") || null,
        password: form.get("password"),
        full_name: form.get("full_name"),
        vehicle_plate: form.get("vehicle_plate") || null,
        device_pubkey_ed25519: form.get("device_pubkey_ed25519") || null,
        role: form.get("role"),
      }),
    );
  }
  async function rotateKey(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const orgId = String(form.get("org_id"));
    const newKey = String(form.get("new_pubkey_ed25519"));
    const nextVersion = Number(form.get("new_key_version"));
    const payload = {
      org_id: orgId,
      from_key_version: nextVersion - 1,
      to_key_version: nextVersion,
      new_pubkey_ed25519: newKey,
    };
    await run(
      `admin/organizations/${orgId}/rotate-key`,
      jsonRequest({
        new_pubkey_ed25519: newKey,
        new_key_version: nextVersion,
        rotation_sig: await signPayload(payload),
        revoke_reason: form.get("revoke_reason") || "ROTATED",
      }),
    );
  }
  async function provisionNtag(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await run(
      "admin/ntag-tags",
      jsonRequest({
        uid_hex: String(form.get("uid_hex")).toUpperCase(),
        sdm_file_read_key_hex: form.get("sdm_file_read_key_hex"),
      }),
    );
    event.currentTarget.reset();
  }
  async function resolveConflict(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await run(
      `admin/sync-conflicts/${form.get("conflict_id")}/resolve`,
      jsonRequest({
        resolution_code: form.get("resolution_code"),
        resolution_note: form.get("resolution_note") || null,
      }),
    );
  }
  return (
    <>
      <Card title="Organization & DID">
        <form className="form-stack" onSubmit={createOrganization}>
          <Field name="did" label="DID" placeholder="did:web:example.mn" />
          <Field name="name" label="Organization name" />
          <div className="field">
            <label htmlFor="org_type">Organization type</label>
            <select id="org_type" name="org_type">
              <option>MINE</option>
              <option>TRANSPORT</option>
              <option>ENERGY</option>
              <option>LAB</option>
              <option>BUYER_CUSTOMS</option>
              <option>REGULATOR</option>
            </select>
          </div>
          <Field
            name="mrpam_reg_no"
            label="MRPAM registration"
            required={false}
          />
          <Field
            name="accreditation_id"
            label="Accreditation ID"
            required={false}
          />
          <Field
            name="active_pubkey_ed25519"
            label="Active Ed25519 public key"
          />
          <button className="button primary" disabled={busy}>
            Organization үүсгэх
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => run("admin/organizations")}
          >
            Organizations жагсаах
          </button>
        </form>
      </Card>
      <Card title="User provisioning">
        <form className="form-stack" onSubmit={createUser}>
          <Field
            name="org_id"
            label="Organization UUID (admin бол хоосон)"
            required={false}
          />
          <Field name="email" label="Email" type="email" required={false} />
          <Field
            name="phone_e164"
            label="Phone +976…"
            type="tel"
            required={false}
          />
          <Field
            name="password"
            label="Initial password (12+ chars)"
            type="password"
            minLength={12}
            autoComplete="new-password"
          />
          <Field name="full_name" label="Full name" />
          <Field name="vehicle_plate" label="Vehicle plate" required={false} />
          <Field
            name="device_pubkey_ed25519"
            label="User-ийн төхөөрөмжөөс авсан Ed25519 public key"
            required={false}
          />
          <div className="field">
            <label htmlFor="role">Role</label>
            <select id="role" name="role">
              <option>MINE_OPERATOR</option>
              <option>DRIVER</option>
              <option>ENERGY_PROVIDER</option>
              <option>LAB_AUDITOR</option>
              <option>CUSTOMS_BUYER</option>
              <option>SECURITY_ADMIN</option>
            </select>
          </div>
          <button className="button primary" disabled={busy}>
            User үүсгэх
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => run("admin/users")}
          >
            Users жагсаах
          </button>
        </form>
      </Card>
      <Card title="DID key rotation">
        <form className="form-stack" onSubmit={guard(rotateKey)}>
          <Field name="org_id" label="Organization UUID" />
          <Field name="new_pubkey_ed25519" label="New Ed25519 public key" />
          <Field
            name="new_key_version"
            label="Next key version"
            type="number"
            min="2"
            step="1"
          />
          <Field name="revoke_reason" label="Revoke reason" required={false} />
          <p className="muted">
            Одоогийн organization key энэ browser signer-тэй таарч байвал
            rotation payload автоматаар гарын үсэг зурагдана.
          </p>
          <button className="button primary" disabled={busy}>
            Гарын үсэг зурж key rotate
          </button>
        </form>
      </Card>
      <Card title="NTAG 424 DNA provisioning">
        <form className="form-stack" onSubmit={provisionNtag}>
          <Field
            name="uid_hex"
            label="Tag UID (14 hex)"
            pattern="[0-9A-Fa-f]{14}"
          />
          <div className="field">
            <label htmlFor="sdm_file_read_key_hex">
              SDM File Read Key (32 hex)
            </label>
            <input
              id="sdm_file_read_key_hex"
              name="sdm_file_read_key_hex"
              type="password"
              autoComplete="off"
              pattern="[0-9A-Fa-f]{32}"
              required
            />
          </div>
          <p className="muted">
            Түлхүүр хариунд буцаж харагдахгүй; сервер KMS KEK-ээр шифрлэж
            хадгална.
          </p>
          <button className="button primary" disabled={busy}>
            Tag provision
          </button>
        </form>
      </Card>
      <Card title="Offline sync conflicts">
        <div className="form-stack">
          <button
            className="button secondary"
            disabled={busy}
            onClick={() => run("admin/sync-conflicts")}
          >
            Шийдээгүй зөрчлүүд
          </button>
          <form className="form-stack" onSubmit={resolveConflict}>
            <Field name="conflict_id" label="Conflict UUID" />
            <div className="field">
              <label htmlFor="resolution_code">Шийдвэр</label>
              <select id="resolution_code" name="resolution_code">
                <option value="SUPERSEDED_LOCAL">
                  Local өөрчлөлтийг хүчингүй болгох
                </option>
                <option value="RETRY_AS_NEW_REVISION">
                  Шинэ revision болгон дахин оролдох
                </option>
                <option value="INVALID_MUTATION">Хүчингүй mutation</option>
              </select>
            </div>
            <Field name="resolution_note" label="Тайлбар" required={false} />
            <button className="button primary" disabled={busy}>
              Зөрчил шийдэх
            </button>
          </form>
        </div>
      </Card>
      <Card title="7-column ledger">
        <button
          className="button primary"
          disabled={busy}
          onClick={() => run("audit/logs")}
        >
          Audit logs
        </button>
      </Card>
      <Card title="Chain verification">
        <button
          className="button primary"
          disabled={busy}
          onClick={() => run("audit/verify?chain_id=global")}
        >
          Global chain verify
        </button>
      </Card>
    </>
  );
}

type FieldProps = { name: string; label: string; required?: boolean } & Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "name" | "required"
>;
function Field({ name, label, required = true, ...props }: FieldProps) {
  return (
    <div className="field">
      <label htmlFor={name}>{label}</label>
      <input id={name} name={name} required={required} {...props} />
    </div>
  );
}
function jsonRequest(
  body: unknown,
  headers: Record<string, string> = {},
): RequestInit {
  return {
    method: "POST",
    headers: { "content-type": "application/json", ...headers },
    body: JSON.stringify(body),
  };
}
function bytesToBase64(bytes: Uint8Array) {
  let binary = "";
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary);
}
