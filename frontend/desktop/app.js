const encoder = new TextEncoder();
const decoder = new TextDecoder();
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
let csvText = "";
let csvPresetKey = "";
let csvErrorReport = "";
let csvReviewRows = [];
let csvPage = 0;
let csvEditsPending = false;
const csvEdits = new Map();
const csvQueuedRows = new Set();
let validatedRows = [];

function apiBase() {
  return document.querySelector("#api").value.trim().replace(/\/$/, "");
}

function nativeFetch(url, init) {
  return window.__TAURI__.http.fetch(url, init);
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

async function storeSession(body) {
  const { stronghold, client } = await vaultClient();
  const store = client.getStore();
  await store.insert("access_token", Array.from(encoder.encode(body.access_token)));
  await store.insert("refresh_token", Array.from(encoder.encode(body.refresh_token)));
  await stronghold.save();
  const db = window.__TAURI__.sql.get("sqlite:mineraproof-desktop.db");
  await db.execute(
    "insert into session_metadata(singleton,role,updated_at_utc) values(1,$1,$2) on conflict(singleton) do update set role=excluded.role,updated_at_utc=excluded.updated_at_utc",
    [body.role, new Date().toISOString()],
  );
}

async function accessToken() {
  const { client } = await vaultClient();
  const value = await client.getStore().get("access_token");
  if (!value) throw new Error("Stronghold session байхгүй.");
  return decoder.decode(value);
}

async function refreshSession() {
  const { client } = await vaultClient();
  const value = await client.getStore().get("refresh_token");
  if (!value) throw new Error("Stronghold refresh session байхгүй.");
  const response = await nativeFetch(`${apiBase()}/api/v1/auth/refresh`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ refresh_token: decoder.decode(value) }),
  });
  const body = await response.json();
  if (!response.ok) throw new Error(body.code || "SESSION_REFRESH_FAILED");
  await storeSession(body);
  return body.access_token;
}

async function authorizedFetch(path, init = {}) {
  let token = await accessToken();
  const send = () => nativeFetch(`${apiBase()}${path}`, {
    ...init,
    headers: { ...(init.headers || {}), "authorization": `Bearer ${token}` },
  });
  let response = await send();
  if (response.status === 401) {
    token = await refreshSession();
    response = await send();
  }
  return response;
}

document.querySelector("#remote").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  button.disabled = true;
  challenge.textContent = "Ephemeral key үүсгэж байна…";
  try {
    const base = apiBase();
    const keys = await crypto.subtle.generateKey("Ed25519", true, ["sign", "verify"]);
    const publicKey = b64url(await crypto.subtle.exportKey("raw", keys.publicKey));
    const socket = new WebSocket(base.replace(/^http/, "ws") + "/api/v1/auth/remote-ws");
    let countdown;
    let exchanging = false;
    socket.addEventListener("message", async ({ data }) => {
      try {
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
          const response = await nativeFetch(`${base}/api/v1/auth/remote-login`, {
            method: "POST", headers: { "content-type": "application/json" },
            body: JSON.stringify({ ticket: frame.ticket, fingerprint: frame.fingerprint }),
          });
          const body = await response.json();
          if (!response.ok) throw new Error(body.code || "REMOTE_LOGIN_FAILED");
          await storeSession(body);
          session.textContent = `Remote session approved (${body.role}) · Stronghold-д хадгалав.`;
          session.className = "mono ok";
          challenge.textContent = "Нэвтрэлт баталгаажлаа.";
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
    const response = await nativeFetch(`${apiBase()}/api/v1/auth/login`, {
      method: "POST", headers: { "content-type": "application/json" },
      body: JSON.stringify({
        identifier: document.querySelector("#identifier").value,
        password: document.querySelector("#password").value,
      }),
    });
    const body = await response.json();
    if (!response.ok) throw new Error(body.code || "LOGIN_FAILED");
    await storeSession(body);
    document.querySelector("#password").value = "";
    session.textContent = `Authenticated (${body.role}) · Stronghold-д хадгалав.`;
    session.className = "mono ok";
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
    return [String(row_index), current.ticket_no, current.truck_plate, current.mv_license]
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

async function requestCsvValidation(options) {
  const response = await authorizedFetch("/api/v1/tools/weighbridge/validate", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ csv_text: csvText, ...options }),
  });
  const body = await response.json();
  if (!response.ok) throw new Error(body.detail?.detail?.code || body.code || "CSV_VALIDATION_FAILED");
  return body;
}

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
  const bytes = Uint8Array.from(atob(csvErrorReport), (character) => character.charCodeAt(0));
  downloadCsv("mineraproof-weighbridge-errors.csv", bytes);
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
    if (file.size > 5 * 1024 * 1024) throw new Error("CSV файл 5 MB-аас их байна.");
    csvText = await file.text();
    const { columns, required_columns: required } = await requestCsvValidation({ inspect_headers: true });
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
    const body = await requestCsvValidation({
      column_map: mapping,
      include_review_rows: true,
      row_edits: Object.fromEntries(csvEdits),
    });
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
    const batchTooLarge = validatedRows.length > 5000;
    csvQueue.disabled = validatedRows.length === 0 || batchTooLarge;
    csvStatus.textContent = `${validatedRows.length} зөв мөр · ${errorCount} алдаатай мөр.`;
    if (batchTooLarge) csvStatus.textContent += " CSV-г 5000 хүртэл зөв мөртэй хэсгүүдэд хуваана уу.";
    csvStatus.className = errorCount || batchTooLarge ? "mono" : "mono ok";
    csvErrorReport = body.error_csv_b64;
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
    const db = window.__TAURI__.sql.get("sqlite:mineraproof-desktop.db");
    await db.execute(
      "insert into weighbridge_outbox(id,payload_json,state,created_at_utc) values($1,$2,'QUEUED_LOCAL',$3)",
      [crypto.randomUUID(), JSON.stringify({ rows: validatedRows.map(({ values }) => values) }), new Date().toISOString()],
    );
    csvStatus.textContent = `${validatedRows.length} мөр сервер рүү илгээх дараалалд хадгалагдлаа.`;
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
  const base = apiBase();
  try {
    const response = await nativeFetch(`${base}/healthz`, { signal: AbortSignal.timeout(4000) });
    if (!syncing && base === apiBase()) setSyncState(response.ok && navigator.onLine ? "online" : "offline-local");
  } catch {
    if (!syncing && base === apiBase()) setSyncState("offline-local");
  }
}

window.addEventListener("online", probeSyncConnection);
window.addEventListener("offline", () => setSyncState("offline-local"));
document.querySelector("#api").addEventListener("change", probeSyncConnection);
document.querySelector("#sync-connection").addEventListener("click", probeSyncConnection);
void probeSyncConnection();

syncButton.addEventListener("click", async () => {
  if (syncing) return;
  syncing = true;
  let state = "error-needs-action";
  setSyncState("reconnecting");
  try {
    const db = window.__TAURI__.sql.get("sqlite:mineraproof-desktop.db");
    const rows = await db.select("select id,payload_json from weighbridge_outbox where state in ('QUEUED_LOCAL','ERROR_NEEDS_ACTION') order by created_at_utc");
    let synced = 0;
    let completed = 0;
    if (rows.length) setSyncState("resyncing", completed, rows.length);
    for (const row of rows) {
      const payload = JSON.parse(row.payload_json);
      const response = await authorizedFetch("/api/v1/tools/weighbridge/import", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ batch_id: row.id, rows: payload.rows }),
      });
      const body = await response.json();
      if (!response.ok) {
        await db.execute("update weighbridge_outbox set state='ERROR_NEEDS_ACTION' where id=$1", [row.id]);
        throw new Error(body.code || "WEIGHBRIDGE_IMPORT_FAILED");
      }
      await db.execute("update weighbridge_outbox set state='SYNCED_SERVER' where id=$1", [row.id]);
      synced += Number(body.imported || 0);
      setSyncState("resyncing", ++completed, rows.length);
    }
    document.querySelector("#outbox-status").textContent = `${rows.length} batch синк хийж, ${synced} жинлэлтийг серверт хадгаллаа.`;
    document.querySelector("#outbox-status").className = "mono ok";
    state = "online";
  } catch (error) {
    document.querySelector("#outbox-status").textContent = String(error);
    document.querySelector("#outbox-status").className = "mono";
  } finally {
    syncing = false;
    setSyncState(navigator.onLine ? state : "offline-local");
  }
});

document.querySelector("#outbox").addEventListener("click", async () => {
  const db = window.__TAURI__.sql.get("sqlite:mineraproof-desktop.db");
  const rows = await db.select("select id,state,created_at_utc from weighbridge_outbox order by created_at_utc");
  document.querySelector("#outbox-status").textContent = rows.length
    ? rows.map((row) => `${row.created_at_utc} · ${row.state} · ${row.id}`).join("\n")
    : "Queue хоосон.";
});
