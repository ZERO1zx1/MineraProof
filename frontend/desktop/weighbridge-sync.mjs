import { normalizeApiOrigin, normalizeUuid } from "./api-client.mjs";
import { COLUMNS, MAX_BATCH_ROWS, MV_LICENSE, rowErrors } from "./weighbridge-csv.mjs";

function wholeBatch(raw, license) {
  if (!Array.isArray(raw) || !raw.length || raw.length > MAX_BATCH_ROWS || !MV_LICENSE.test(license)) return false;
  return raw.every((row, i) => row && Object.keys(row).length === COLUMNS.length
    && row.mv_license === license && !rowErrors(row, i + 1).length);
}

export function boundBatch(item, origin, owner) {
  const base = normalizeApiOrigin(origin, { authenticated: true });
  if (item.api_origin !== base || item.owner_user_id !== normalizeUuid(owner)) throw new Error("OUTBOX_BINDING_MISMATCH");
  const batch_id = normalizeUuid(item.id);
  const lot_id = normalizeUuid(item.lot_id);
  const data = JSON.parse(item.payload_json);
  if (!wholeBatch(data?.rows, item.mv_license)) throw new Error("INVALID_LOCAL_BATCH");
  return { batch_id, lot_id, rows: data.rows };
}

export function queuedRowsMatch(rows, license) {
  return wholeBatch(rows, license);
}

const PERMANENT = new Set([400, 403, 404, 409, 410, 413, 415, 422]);

function validReceipt(body, batch) {
  return body?.batch_id === batch.batch_id && body.lot_id === batch.lot_id
    && Array.isArray(body.lot_ids) && body.lot_ids.length === 1 && body.lot_ids[0] === batch.lot_id
    && Number.isSafeInteger(body.imported) && body.imported >= 0
    && Number.isSafeInteger(body.duplicates) && body.duplicates >= 0
    && body.imported + body.duplicates === batch.rows.length
    && typeof body.batch_jcs_sha256 === "string" && /^[0-9a-f]{64}$/.test(body.batch_jcs_sha256);
}

export async function syncWeighbridge(items, { origin, owner, send, settle, progress }) {
  let completed = 0, synced = 0, duplicates = 0, invalid = 0;
  for (const item of items) {
    let payload;
    try { payload = boundBatch(item, origin, owner); } catch {
      await settle(item.id, "ERROR_NEEDS_ACTION", "INVALID_LOCAL_BATCH");
      invalid++;
      progress(++completed, items.length);
      continue;
    }
    const response = await send(payload);
    if (!response.ok) {
      if (!PERMANENT.has(response.status)) throw new Error(`WEIGHBRIDGE_IMPORT_${response.status}`);
      const body = await response.json().catch(() => null);
      const code = typeof body?.code === "string" && /^[A-Z0-9_]{1,80}$/.test(body.code)
        ? body.code : `WEIGHBRIDGE_IMPORT_${response.status}`;
      await settle(item.id, "ERROR_NEEDS_ACTION", code);
      invalid++;
    } else {
      const receipt = await response.json();
      // Fail closed on an unexpected response (old server, proxy, or unbound
      // receipt). Leave queued; a retry uses the same immutable batch ID.
      if (!(response.status === 200 || response.status === 201) || !validReceipt(receipt, payload)) {
        throw new Error("WEIGHBRIDGE_RECEIPT_MISMATCH");
      }
      await settle(item.id, "SYNCED_SERVER", null);
      synced += receipt.imported;
      duplicates += receipt.duplicates;
    }
    progress(++completed, items.length);
  }
  return { completed, synced, duplicates, invalid };
}
