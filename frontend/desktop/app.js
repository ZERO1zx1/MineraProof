import {
  nativeApiFetch, normalizeApiOrigin, normalizeUuid, originAuth, remoteSocketTarget, sessionKey,
} from "./api-client.mjs";
import { errorCsv, inspectCsv, MAX_BATCH_ROWS, MAX_CSV_BYTES, MV_LICENSE, validateCsv } from "./weighbridge-csv.mjs";
import { queuedRowsMatch, syncWeighbridge } from "./weighbridge-sync.mjs";

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });
const apiInput = document.querySelector("#api");
const lotInput = document.querySelector("#weighbridge-lot");
const lotOptions = document.querySelector("#weighbridge-known-lots");
const lotStatus = document.querySelector("#weighbridge-lot-status");
const identifyLot = document.querySelector("#weighbridge-check-lot");
const storeDb = () => window.__TAURI__.sql.get("sqlite:mineraproof-desktop.db");
const challenge = document.querySelector("#challenge");
const qrContainer = document.querySelector("#qr");
const session = document.querySelector("#session");
const csvStatus = document.querySelector("#csv-status");
const csvInput = document.querySelector("#csv");
const csvColumns = document.querySelector("#csv-columns");
const csvColumnFields = document.querySelector("#csv-column-fields");
const csvValidate = document.querySelector("#validate-csv");
const csvQueue = document.querySelector("#queue-csv");
const csvReview = document.querySelector("#csv-review");
const csvRows = document.querySelector("#csv-rows");
const csvErrorsOnly = document.querySelector("#csv-errors-only");
const csvSearch = document.querySelector("#csv-search");
const csvPrevious = document.querySelector("#csv-prev");
const csvNext = document.querySelector("#csv-next");
const csvPageLabel = document.querySelector("#csv-page");
const csvShortcuts = document.querySelector("#csv-shortcut-dialog");
const csvDownload = document.querySelector("#download-csv-errors");
const csvTemplate = "ticket_no,truck_plate,gross_kg,tare_kg,net_kg,weighed_at_utc,mv_license\r\n";
const syncStatus = document.querySelector("#sync-state");
const syncProgress = document.querySelector("#sync-progress");
const syncButton = document.querySelector("#sync-outbox");
let syncing = false;
let remoteSocket;
let vaultOperations = Promise.resolve();
let lotLookup = 0;
let csvText = "";
let csvPresetKey = "";
let csvErrorReport = "";
let csvReviewRows = [];
let csvPage = 0;
let csvEditsPending = false;
const csvEdits = new Map();
const csvQueuedRows = new Set();
let validatedRows = [];

function apiBase(authenticated = false) {
  return normalizeApiOrigin(apiInput.value, { authenticated });
}

function isCurrentOrigin(origin) {
  try { return apiBase() === origin; } catch { return false; }
}

function fetchApi(origin, path, init) {
  return nativeApiFetch((url, options) => window.__TAURI__.http.fetch(url, options), origin, path, init);
}

function b64url(bytes) {
  let binary = "";
  for (const byte of new Uint8Array(bytes)) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

async function signedProof(privateKey, domain, payload) {
  const canonical = JSON.stringify(payload, Object.keys(payload).sort());
  const digest = await crypto.subtle.digest("SHA-256", encoder.encode(canonical));
  const prefix = encoder.encode(domain);
  const message = new Uint8Array(prefix.length + digest.byteLength);
  message.set(prefix);
  message.set(new Uint8Array(digest), prefix.length);
  return b64url(await crypto.subtle.sign("Ed25519", privateKey, message));
}

async function vaultClient() {
  const password = document.querySelector("#vault-password").value;
  if (password.length < 12) throw new Error("Stronghold passphrase 12+ тэмдэгт байна.");
  const root = await window.__TAURI__.path.appDataDir();
  const path = await window.__TAURI__.path.join(root, "mineraproof-session.hold");
  const stronghold = await window.__TAURI__.stronghold.Stronghold.load(path, password);
  let client;
  try { client = await stronghold.loadClient("mineraproof-session"); }
  catch { client = await stronghold.createClient("mineraproof-session"); }
  return { stronghold, client };
}

function withVault(operation) {
  const result = vaultOperations.then(operation);
  vaultOperations = result.catch(() => {});
  return result;
}

async function readSession(origin) {
  return withVault(async () => {
    const { client } = await vaultClient();
    const bytes = await client.getStore().get(sessionKey(origin));
    if (!bytes) return null;
    return JSON.parse(decoder.decode(bytes));
  });
}

async function writeSession(origin, record, expectedRefresh) {
  return withVault(async () => {
    const { stronghold, client } = await vaultClient();
    const store = client.getStore();
    const key = sessionKey(origin);
    if (expectedRefresh !== undefined) {
      const bytes = await store.get(key);
      if (!bytes || JSON.parse(decoder.decode(bytes)).refresh_token !== expectedRefresh) return false;
    }
    await store.insert(key, Array.from(encoder.encode(JSON.stringify(record))));
    // v1 values have no trusted origin or migration source: never read or reuse.
    await store.remove("access_token").catch(() => {});
    await store.remove("refresh_token").catch(() => {});
    await stronghold.save();
    return true;
  });
}

const { authorizedFetch, saveAuthenticated, sessionIdentity } = originAuth({ fetchApi, readSession, writeSession });

document.querySelector("#remote").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  button.disabled = true;
  challenge.textContent = "Ephemeral key үүсгэж байна…";
  try {
    const base = apiBase(true);
    const keys = await crypto.subtle.generateKey("Ed25519", true, ["sign", "verify"]);
    const publicKey = b64url(await crypto.subtle.exportKey("raw", keys.publicKey));
    if (!isCurrentOrigin(base)) throw new Error("API хаяг өөрчлөгдсөн. Нэвтрэлтийг дахин эхлүүлнэ үү.");
    const socket = new WebSocket(remoteSocketTarget(base));
    remoteSocket = socket;
    let countdown;
    let exchanging = false;
    socket.addEventListener("message", async ({ data }) => {
      try {
        if (!isCurrentOrigin(base)) return socket.close();
        const frame = JSON.parse(data);
        if (frame.type === "hello") {
          socket.send(JSON.stringify({
            desktop_pubkey: publicKey,
            nonce_proof: await signedProof(keys.privateKey, "MineraProof-RemoteWS-v1:", { nonce: frame.nonce }),
            desktop_os: navigator.platform,
          }));
        } else if (frame.type === "pending_remote_init") {
          const qr = qrcode(0, "M");
          qr.addData(frame.qr_uri);
          qr.make();
          qrContainer.innerHTML = qr.createSvgTag({ cellSize: 4, margin: 2, scalable: true });
          const expiresAt = Date.now() + 60_000;
          const tick = () => {
            const seconds = Math.max(0, Math.ceil((expiresAt - Date.now()) / 1000));
            challenge.textContent = `Тааруулах код ${frame.match_code} · ${seconds} сек`;
            if (seconds === 0) socket.close();
          };
          tick();
          countdown = setInterval(tick, 250);
        } else if (frame.type === "pending_ticket") {
          exchanging = true;
          clearInterval(countdown);
          qrContainer.replaceChildren();
          challenge.textContent = "Нэвтрэх эрх баталгаажуулж байна…";
          const response = await fetchApi(base, "/api/v1/auth/remote-login", {
            method: "POST", headers: { "content-type": "application/json" },
            body: JSON.stringify({ ticket: frame.ticket, fingerprint: frame.fingerprint }),
          });
          const body = await response.json();
          if (!response.ok) throw new Error(body.code || "REMOTE_LOGIN_FAILED");
          await saveAuthenticated(base, body);
          if (isCurrentOrigin(base)) {
            void refreshLotOptions();
            session.textContent = `Нэвтэрсэн (${body.role}) · ${base}`;
            session.className = "mono ok";
            challenge.textContent = "Нэвтрэлт баталгаажлаа.";
          }
          button.disabled = false;
          socket.close();
        }
      } catch (error) {
        challenge.textContent = String(error);
        button.disabled = false;
        socket.close();
      }
    });
    socket.addEventListener("close", () => {
      clearInterval(countdown);
      if (remoteSocket !== socket) return;
      remoteSocket = undefined;
      qrContainer.replaceChildren();
      if (!exchanging && button.disabled) {
        button.disabled = false;
        challenge.textContent = "Холболт дууссан. Дахин QR үүсгэж болно.";
      }
    });
  } catch (error) {
    challenge.textContent = String(error);
    button.disabled = false;
  }
});

document.querySelector("#login").addEventListener("click", async () => {
  try {
    const base = apiBase(true);
    const response = await fetchApi(base, "/api/v1/auth/login", {
      method: "POST", headers: { "content-type": "application/json" },
      body: JSON.stringify({
        identifier: document.querySelector("#identifier").value,
        password: document.querySelector("#password").value,
      }),
    });
    const body = await response.json();
    if (!response.ok) throw new Error(body.code || "LOGIN_FAILED");
    await saveAuthenticated(base, body);
    document.querySelector("#password").value = "";
    if (isCurrentOrigin(base)) {
      void refreshLotOptions();
      session.textContent = `Нэвтэрсэн (${body.role}) · ${base}`;
      session.className = "mono ok";
    }
  } catch (error) {
    session.textContent = String(error);
    session.className = "mono";
  }
});

function clearCsvValidation() {
  validatedRows = [];
  csvErrorReport = "";
  csvReviewRows = [];
  csvPage = 0;
  csvEditsPending = false;
  csvEdits.clear();
  csvQueue.disabled = true;
  csvReview.hidden = true;
  csvRows.replaceChildren();
  csvSearch.value = "";
  csvDownload.hidden = true;
}

function renderCsvReview() {
  const search = csvSearch.value.trim().toLowerCase();
  const rows = csvReviewRows.filter(({ row_index, values, errors }) => {
    if (csvErrorsOnly.checked && !errors.length) return false;
    const current = { ...values, ...csvEdits.get(row_index) };
    return [String(row_index), current?.ticket_no, current?.truck_plate, current?.mv_license]
      .some((value) => value?.toLowerCase().includes(search));
  });
  const pageSize = 10;
  const pageCount = Math.ceil(rows.length / pageSize);
  csvPage = Math.max(0, Math.min(csvPage, pageCount - 1));
  csvPageLabel.value = pageCount ? `${csvPage + 1} / ${pageCount}` : "Мөр олдсонгүй";
  csvPrevious.disabled = csvPage === 0;
  csvNext.disabled = csvPage + 1 >= pageCount;
  csvRows.replaceChildren();
  for (const { row_index, values, errors } of rows.slice(csvPage * pageSize, (csvPage + 1) * pageSize)) {
    const article = document.createElement("article");
    const heading = document.createElement("strong");
    heading.textContent = `Мөр ${row_index}`;
    article.append(heading);
    if (errors.length) {
      const list = document.createElement("ul");
      list.className = "csv-row-errors mono";
      list.id = `csv-errors-${row_index}`;
      for (const { column, message } of errors) {
        const item = document.createElement("li");
        item.textContent = column ? `${column} · ${message}` : message;
        list.append(item);
      }
      article.append(list);
    }
    if (values) {
      const fields = document.createElement("div");
      fields.className = "csv-edit-fields";
      const locked = csvQueuedRows.has(row_index);
      for (const [name, value] of Object.entries(values)) {
        const label = document.createElement("label");
        label.textContent = name;
        const input = document.createElement("input");
        input.value = csvEdits.get(row_index)?.[name] ?? value;
        input.readOnly = locked;
        if (errors.some(({ column }) => column === name)) {
          input.setAttribute("aria-invalid", "true");
          input.setAttribute("aria-describedby", `csv-errors-${row_index}`);
        }
        input.addEventListener("input", () => {
          const edits = csvEdits.get(row_index) ?? {};
          edits[name] = input.value;
          csvEdits.set(row_index, edits);
          csvEditsPending = true;
          csvQueue.disabled = true;
          csvDownload.hidden = true;
          csvStatus.textContent = "Зассан мөрүүдийг дахин шалгана уу.";
          csvStatus.className = "mono";
        });
        label.append(input);
        fields.append(label);
      }
      article.append(fields);
      if (locked) {
        const stored = document.createElement("p");
        stored.textContent = "Дараалалд хадгалсан";
        article.append(stored);
      }
    }
    csvRows.append(article);
  }
}

csvSearch.addEventListener("input", () => {
  csvPage = 0;
  renderCsvReview();
});
csvErrorsOnly.addEventListener("change", () => {
  csvPage = 0;
  renderCsvReview();
});
csvPrevious.addEventListener("click", () => {
  csvPage--;
  renderCsvReview();
});
csvNext.addEventListener("click", () => {
  csvPage++;
  renderCsvReview();
});
document.querySelector("#csv-shortcuts").addEventListener("click", () => csvShortcuts.showModal());
document.addEventListener("keydown", (event) => {
  if (event.repeat || event.isComposing || csvShortcuts.open) return;
  if (event.key === "?" && !event.target.matches("input, textarea, select")) {
    csvShortcuts.showModal();
    return;
  }
  if (!event.ctrlKey && !event.metaKey) return;
  switch (event.key.toLowerCase()) {
    case "n":
      if (csvInput.disabled) return;
      event.preventDefault();
      csvInput.click();
      break;
    case "f":
      if (csvReview.hidden || csvReview.disabled) return;
      event.preventDefault();
      csvSearch.focus();
      csvSearch.select();
      break;
    case "s":
      event.preventDefault();
      if (!csvQueue.disabled) csvQueue.click();
      else if (csvEditsPending || csvReview.hidden) csvValidate.click();
      break;
  }
});

async function refreshLotOptions() {
  const version = ++lotLookup;
  lotOptions.replaceChildren();
  try {
    const base = apiBase(true);
    if (!validVaultPassphrase()) return;
    const { user_id } = await sessionIdentity(base);
    const lots = await storeDb().select(
      "select lot_id,lot_code,mv_license from weighbridge_lot_cache where api_origin=$1 and owner_user_id=$2 order by verified_at_utc desc limit 100",
      [base, user_id],
    );
    if (version !== lotLookup || !isCurrentOrigin(base)) return;
    for (const lot of lots) lotOptions.append(new Option(`${lot.lot_code} · ${lot.mv_license}`, lot.lot_id));
  } catch { /* No saved lots are available for this origin. */ }
}

function validVaultPassphrase() {
  return document.querySelector("#vault-password").value.length >= 12;
}

async function cachedLot(origin, id, owner) {
  const [saved] = await storeDb().select(
    "select lot_id,lot_code,mv_license from weighbridge_lot_cache where api_origin=$1 and lot_id=$2 and owner_user_id=$3",
    [origin, id, owner],
  );
  if (!saved) throw new Error("Энэ багцыг энэ сервер дээр онлайнаар нэг удаа баталгаажуулж хадгална уу.");
  return saved;
}

document.querySelector("#weighbridge-list-lots").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  button.disabled = true;
  const version = ++lotLookup;
  try {
    const origin = apiBase(true);
    const { user_id, role } = await sessionIdentity(origin);
    if (role !== "MINE_OPERATOR") throw new Error("Уурхайн эрхтэй хэрэглэгчээр нэвтэрнэ үү.");
    const response = await authorizedFetch(origin, "/api/v1/lots", {}, user_id);
    if (!response.ok) throw new Error("Багцын жагсаалт ачаалсангүй.");
    const data = await response.json();
    if (!Array.isArray(data?.items)) throw new Error("Багцын жагсаалтын хариу буруу байна.");
    if (version !== lotLookup || !isCurrentOrigin(origin)) return;
    const options = [];
    for (const item of data.items.slice(0, 500)) {
      if (typeof item?.lot_code !== "string" || !MV_LICENSE.test(item.mv_license)) continue;
      try { options.push(new Option(`${item.lot_code} · ${item.mv_license}`, normalizeUuid(item.id))); } catch { /* ignore malformed metadata */ }
    }
    lotOptions.replaceChildren(...options);
    lotStatus.textContent = options.length ? "Дугаар, код эсвэл лицензээр жагсаалтаас сонгоод баталгаажуулна уу."
      : "Энэ хэрэглэгчид сонгох багц олдсонгүй.";
  } catch (error) {
    if (version === lotLookup) lotStatus.textContent = String(error);
  } finally { button.disabled = false; }
});

identifyLot.addEventListener("click", async () => {
  identifyLot.disabled = true;
  lotStatus.textContent = "Багцыг шалгаж байна…";
  try {
    const base = apiBase(true);
    const lotId = normalizeUuid(lotInput.value);
    if (!navigator.onLine) throw new Error("Оффлайн үед өмнө хадгалсан багцыг сонгоно уу.");
    const { user_id } = await sessionIdentity(base);
    const response = await authorizedFetch(base, `/api/v1/lots/${lotId}`, {}, user_id);
    if (!response.ok) throw new Error("Багц олдсонгүй эсвэл харах эрхгүй байна.");
    const lot = await response.json();
    if (lot.id !== lotId || typeof lot.lot_code !== "string" || !lot.lot_code || !MV_LICENSE.test(lot.mv_license)) {
      throw new Error("Сервер баталгаатай багцын ID, код, лиценз буцаасангүй.");
    }
    await storeDb().execute(
      `insert into weighbridge_lot_cache(api_origin,lot_id,owner_user_id,lot_code,mv_license,verified_at_utc)
       values ($1,$2,$3,$4,$5,$6) on conflict(api_origin,lot_id,owner_user_id) do update set
         lot_code=excluded.lot_code,mv_license=excluded.mv_license,verified_at_utc=excluded.verified_at_utc`,
      [base, lotId, user_id, lot.lot_code, lot.mv_license, new Date().toISOString()],
    );
    if (isCurrentOrigin(base) && lotInput.value.trim().toLowerCase() === lotId) {
      lotStatus.textContent = `Оффлайнд хадгаллаа: ${lot.lot_code} · ${lot.mv_license}`;
    }
    void refreshLotOptions();
  } catch (error) {
    lotStatus.textContent = String(error);
  } finally {
    identifyLot.disabled = false;
  }
});
lotInput.addEventListener("input", async () => {
  lotStatus.textContent = "Өмнө хадгалсан багцыг сонгох, эсвэл онлайнаар баталгаажуулах.";
  try {
    const origin = apiBase(true);
    const id = normalizeUuid(lotInput.value);
    if (!validVaultPassphrase()) return;
    const { user_id } = await sessionIdentity(origin);
    const saved = await cachedLot(origin, id, user_id);
    if (isCurrentOrigin(origin) && lotInput.value.trim().toLowerCase() === id) {
      lotStatus.textContent = `Хадгалсан багц: ${saved.lot_code} · ${saved.mv_license}`;
    }
  } catch { /* Leaving the form available lets CSV validation work offline. */ }
});
document.querySelector("#vault-password").addEventListener("change", () => void refreshLotOptions());
void refreshLotOptions();

function downloadCsv(filename, content) {
  const url = URL.createObjectURL(new Blob([content], { type: "text/csv;charset=utf-8" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

document.querySelector("#csv-template").addEventListener("click", () => {
  downloadCsv("mineraproof-weighbridge-template.csv", csvTemplate);
});
csvDownload.addEventListener("click", () => {
  downloadCsv("mineraproof-weighbridge-errors.csv", csvErrorReport);
});

csvInput.addEventListener("change", async () => {
  clearCsvValidation();
  csvQueuedRows.clear();
  csvErrorsOnly.checked = false;
  csvColumns.hidden = true;
  csvColumns.disabled = false;
  csvValidate.disabled = true;
  csvColumnFields.replaceChildren();
  const file = csvInput.files[0];
  if (!file) {
    csvStatus.textContent = "CSV файл сонгоно уу.";
    return;
  }
  csvInput.disabled = true;
  try {
    if (file.size > MAX_CSV_BYTES) throw new Error("CSV файл 5 MiB-аас их байна.");
    try { csvText = decoder.decode(await file.arrayBuffer()); }
    catch { throw new Error("CSV-г UTF-8 кодчиллоор хадгалаад дахин сонгоно уу."); }
    const { columns, required_columns: required } = inspectCsv(csvText);
    csvPresetKey = `mp.weighbridge.columns:${JSON.stringify([...columns].sort())}`;
    let preset = {};
    try { preset = JSON.parse(localStorage.getItem(csvPresetKey)) || {}; } catch {}
    for (const name of required) {
      const label = document.createElement("label");
      label.textContent = `${name} `;
      const select = document.createElement("select");
      select.name = name;
      select.add(new Option("Багана сонгох", ""));
      for (const column of columns) select.add(new Option(column, column));
      const preferred = preset[name] ?? name;
      select.value = columns.includes(preferred) ? preferred : "";
      label.append(select);
      const field = document.createElement("div");
      field.append(label);
      csvColumnFields.append(field);
    }
    csvColumns.hidden = false;
    csvValidate.disabled = false;
    csvStatus.textContent = "Багана бүрийг тааруулаад мөрүүдийг шалгана уу.";
    csvStatus.className = "mono";
  } catch (error) {
    csvStatus.textContent = String(error);
    csvStatus.className = "mono";
  } finally {
    csvInput.disabled = false;
  }
});

csvColumns.addEventListener("change", () => {
  clearCsvValidation();
  csvStatus.textContent = "Шинэ баганын тохиргоогоор мөрүүдийг шалгана уу.";
});
csvValidate.addEventListener("click", async () => {
  csvQueue.disabled = true;
  csvDownload.hidden = true;
  csvInput.disabled = true;
  csvValidate.disabled = true;
  csvColumns.disabled = true;
  csvReview.disabled = true;
  try {
    const selects = [...csvColumnFields.querySelectorAll("select")];
    const mapping = Object.fromEntries(selects.map(({ name, value }) => [name, value]));
    const sources = Object.values(mapping);
    if (sources.some((source) => !source) || new Set(sources).size !== sources.length) {
      throw new Error("Талбар бүрд давхцахгүй багана сонгоно уу.");
    }
    const body = validateCsv(csvText, mapping, csvEdits);
    try { localStorage.setItem(csvPresetKey, JSON.stringify(mapping)); } catch {}
    const errors = new Map();
    for (const error of body.error_rows) {
      const items = errors.get(error.row_index) ?? [];
      items.push(error);
      errors.set(error.row_index, items);
    }
    csvReviewRows = body.review_rows.map((row) => ({
      ...row,
      errors: errors.get(row.row_index) ?? [],
    }));
    validatedRows = csvReviewRows.filter(({ row_index, errors }) => !errors.length && !csvQueuedRows.has(row_index));
    csvEditsPending = false;
    const errorCount = errors.size;
    const batchTooLarge = validatedRows.length > MAX_BATCH_ROWS;
    csvQueue.disabled = validatedRows.length === 0 || batchTooLarge;
    csvStatus.textContent = `Төхөөрөмж дээр шалгав: ${validatedRows.length} зөв мөр · ${errorCount} алдаатай мөр.`;
    if (batchTooLarge) csvStatus.textContent += " CSV-г 5000 хүртэл зөв мөртэй хэсгүүдэд хуваана уу.";
    csvStatus.className = errorCount || batchTooLarge ? "mono" : "mono ok";
    csvErrorReport = errorCsv(body.error_rows);
    csvDownload.hidden = errorCount === 0;
    if (csvReview.hidden || errorCount === 0) csvErrorsOnly.checked = errorCount > 0;
    csvReview.hidden = false;
    renderCsvReview();
  } catch (error) {
    csvStatus.textContent = String(error);
    csvStatus.className = "mono";
  } finally {
    csvInput.disabled = false;
    csvValidate.disabled = false;
    csvColumns.disabled = csvQueuedRows.size > 0;
    csvReview.disabled = false;
  }
});

csvQueue.addEventListener("click", async () => {
  csvQueue.disabled = true;
  csvInput.disabled = true;
  csvValidate.disabled = true;
  csvColumns.disabled = true;
  csvReview.disabled = true;
  try {
    const origin = apiBase(true);
    const id = normalizeUuid(lotInput.value);
    const rows = validatedRows.map(({ values }) => values);
    const { user_id, role } = await sessionIdentity(origin);
    if (role !== "MINE_OPERATOR") throw new Error("Зөвхөн уурхайн эрхтэй хэрэглэгч жинлэлт хадгална.");
    const lot = await cachedLot(origin, id, user_id);
    if (!queuedRowsMatch(rows, lot.mv_license)) {
      throw new Error(`Бүх мөр сонгосон багцын ${lot.mv_license} лицензтэй таарах ёстой. Өөр лицензийн мөрүүдийг тусдаа файл болгоно уу.`);
    }
    await storeDb().execute(
      `insert into weighbridge_outbox(id,payload_json,state,created_at_utc,api_origin,lot_id,mv_license,owner_user_id)
       values($1,$2,'QUEUED_LOCAL',$3,$4,$5,$6,$7)`,
      [crypto.randomUUID(), JSON.stringify({ rows }), new Date().toISOString(), origin, id, lot.mv_license, user_id],
    );
    csvStatus.textContent = `${rows.length} мөр ${lot.lot_code} багцад хадгалагдлаа. Серверт хараахан илгээгээгүй.`;
    csvStatus.className = "mono ok";
    for (const { row_index } of validatedRows) csvQueuedRows.add(row_index);
    validatedRows = [];
    renderCsvReview();
  } catch (error) {
    csvStatus.textContent = String(error);
    csvStatus.className = "mono";
    csvQueue.disabled = false;
  } finally {
    csvInput.disabled = false;
    csvColumns.disabled = csvQueuedRows.size > 0;
    csvValidate.disabled = false;
    csvReview.disabled = false;
  }
});

function setSyncState(state, done = 0, total = 0) {
  syncStatus.dataset.state = state;
  syncStatus.textContent = {
    online: "Сервертэй холбогдсон",
    reconnecting: "Серверийн холболтыг шалгаж байна",
    "offline-local": "Оффлайн · Жинлэлтийг төхөөрөмжид хадгална",
    resyncing: `Синк хийж байна · ${done} / ${total}`,
    "error-needs-action": "Синкийг үргэлжлүүлэхийн өмнө алдааг шалгана уу",
  }[state];
  syncProgress.hidden = state !== "resyncing";
  syncProgress.max = total || 1;
  syncProgress.value = done;
  syncButton.disabled = syncing || state === "offline-local";
}

async function probeSyncConnection() {
  if (syncing) return;
  if (!navigator.onLine) {
    setSyncState("offline-local");
    return;
  }
  setSyncState("reconnecting");
  let base;
  try {
    base = apiBase();
    const response = await fetchApi(base, "/healthz", { signal: AbortSignal.timeout(4000) });
    if (!syncing && isCurrentOrigin(base)) setSyncState(response.ok && navigator.onLine ? "online" : "offline-local");
  } catch {
    if (!syncing && (!base || isCurrentOrigin(base))) setSyncState("offline-local");
  }
}

window.addEventListener("online", probeSyncConnection);
window.addEventListener("offline", () => setSyncState("offline-local"));
apiInput.addEventListener("input", () => {
  remoteSocket?.close();
  document.querySelector("#password").value = "";
  lotLookup++;
  lotOptions.replaceChildren();
  session.textContent = "Нэвтрэлт тус бүр зөвхөн өөрийн API хаягт ашиглагдана.";
  session.className = "mono";
  lotStatus.textContent = "Энэ серверийн хадгалсан багцыг сонгоно уу.";
});
apiInput.addEventListener("change", () => {
  void refreshLotOptions();
  void probeSyncConnection();
});
document.querySelector("#sync-connection").addEventListener("click", probeSyncConnection);
void probeSyncConnection();

const outboxStatus = document.querySelector("#outbox-status");
syncButton.addEventListener("click", async () => {
  if (syncing) return;
  syncing = true;
  apiInput.disabled = true;
  let state = "error-needs-action";
  setSyncState("reconnecting");
  try {
    const origin = apiBase(true);
    const { user_id, role } = await sessionIdentity(origin);
    if (role !== "MINE_OPERATOR") throw new Error("Зөвхөн уурхайн эрхтэй хэрэглэгч жинлэлт синк хийнэ.");
    const db = storeDb();
    const rows = await db.select(
      `select id,payload_json,api_origin,lot_id,mv_license,owner_user_id from weighbridge_outbox
       where state='QUEUED_LOCAL' and api_origin=$1 and owner_user_id=$2 order by created_at_utc,id`,
      [origin, user_id],
    );
    if (rows.length) setSyncState("resyncing", 0, rows.length);
    const result = await syncWeighbridge(rows, {
      origin, owner: user_id,
      send: (payload) => authorizedFetch(origin, "/api/v1/tools/weighbridge/import", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(payload),
      }, user_id),
      settle: (id, state, lastError) => db.execute(
        "update weighbridge_outbox set state=$2,last_error=$3 where id=$1 and state='QUEUED_LOCAL' and api_origin=$4 and owner_user_id=$5",
        [id, state, lastError, origin, user_id],
      ),
      progress: (done, total) => setSyncState("resyncing", done, total),
    });
    outboxStatus.textContent = `${result.completed - result.invalid} багц синк хийлээ · ${result.synced} шинэ мөр · ${result.duplicates} өмнө хадгалсан.`
      + (result.invalid ? ` ${result.invalid} багцыг тусад нь шалгана уу.` : "");
    outboxStatus.className = result.invalid ? "mono" : "mono ok";
    state = result.invalid ? "error-needs-action" : "online";
  } catch (error) {
    outboxStatus.textContent = String(error) + " · Үлдсэн багцуудыг дараа синк хийж болно.";
    outboxStatus.className = "mono";
  } finally {
    syncing = false;
    apiInput.disabled = false;
    setSyncState(navigator.onLine ? state : "offline-local");
  }
});

document.querySelector("#outbox").addEventListener("click", async () => {
  try {
    let origin = null, owner = null;
    try {
      origin = apiBase(true);
      if (validVaultPassphrase()) owner = (await sessionIdentity(origin)).user_id;
    } catch { /* Old unbound entries can still be listed without a session. */ }
    const rows = await storeDb().select(
      `select id,state,created_at_utc,api_origin,lot_id,last_error from weighbridge_outbox
       where api_origin is null or (api_origin=$1 and owner_user_id=$2)
       order by created_at_utc desc limit 100`,
      [origin, owner],
    );
    outboxStatus.textContent = rows.length
      ? rows.map((row) => `${row.created_at_utc} · ${row.state} · ${row.lot_id ?? "Тодорхой багцгүй"} · ${row.api_origin ?? "Сервер баталгаажаагүй"}`
        + (row.last_error === "LOT_BINDING_REQUIRED" ? " · Хуучин багц. Эх CSV-г зөв багцаар дахин оруулна уу."
          : row.last_error ? ` · ${row.last_error}` : "")).join("\n")
      : "Дараалал хоосон.";
    outboxStatus.className = "mono";
  } catch (error) {
    outboxStatus.textContent = String(error);
  }
});
