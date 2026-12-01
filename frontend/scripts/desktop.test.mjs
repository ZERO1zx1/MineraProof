import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import {
  apiTarget, nativeApiFetch, normalizeApiOrigin, originAuth, remoteSocketTarget, sessionKey,
} from "../desktop/api-client.mjs";
import { COLUMNS, errorCsv, inspectCsv, validateCsv } from "../desktop/weighbridge-csv.mjs";
import { boundBatch, syncWeighbridge } from "../desktop/weighbridge-sync.mjs";

const origin = "https://mine.example";
const alternate = "https://other.example";
const user = "b12e1653-0132-4680-ab8a-a7c9bb7730b3";
const secondUser = "2f8a8dab-1bd5-41ee-a804-6b54e9c16346";
const lot = "a3c57429-7228-4599-9872-b63f22b42551";
const firstId = "18eb0ab8-a31f-4531-8a96-2754d6e3a384";
const secondId = "feb5d22d-adb9-4c92-8ded-798f45dff443";
const thirdId = "01159d19-bee0-4ccf-aba2-17d0f088d7aa";
const csvHeader = COLUMNS.join(",");
const mapping = Object.fromEntries(COLUMNS.map((name) => [name, name]));
const csvRow = "WB-1,1234УБА,10.250,5.250,5.000,2026-12-01T08:00:00+08:00,MV-4321";
const sampleRow = validateCsv(csvHeader + "\n" + csvRow, mapping).review_rows[0].values;
const row = (id) => ({
  id, lot_id: lot, api_origin: origin, mv_license: "MV-4321", owner_user_id: user,
  payload_json: JSON.stringify({ rows: [sampleRow] }),
});
const session = (user_id, suffix) => ({
  user_id, access_token: `fixture-access-${suffix}`, refresh_token: `fixture-refresh-${suffix}`, role: "MINE_OPERATOR",
});

test("canonical API origin uses exact HTTPS, sanctioned loopbacks, fixed paths and no native redirects", async () => {
  assert.equal(normalizeApiOrigin(" HTTPS://Mine.EXAMPLE:443/\t"), origin);
  assert.equal(normalizeApiOrigin("http://localhost:8080/", { authenticated: true }), "http://localhost:8080");
  assert.equal(remoteSocketTarget(origin), "wss://mine.example/api/v1/auth/remote-ws");
  assert.equal(sessionKey("HTTPS://Mine.EXAMPLE:443/"), sessionKey(origin));
  assert.notEqual(sessionKey(alternate), sessionKey(origin));
  for (const invalid of [
    "http://mine.example", "https://mine.example/path", "https://mine.example?",
    "https://mine.example/#", "https://mine.example:0/..", "https://mine.example/a/..", "//mine.example",
  ]) {
    assert.throws(() => normalizeApiOrigin(invalid));
  }
  assert.throws(() => normalizeApiOrigin("http://127.0.0.1:18080", { authenticated: true }));
  assert.throws(() => apiTarget("http://127.0.0.1:18080", "/api/v1/auth/refresh"));
  assert.throws(() => apiTarget(origin, "/api/v1/../healthz"));
  const options = [];
  await nativeApiFetch((url, init) => { options.push({ url, init }); }, origin, "/api/v1/lots/" + lot, { maxRedirections: 5 });
  assert.equal(options[0].url, origin + "/api/v1/lots/" + lot);
  assert.equal(options[0].init.maxRedirections, 0);
  assert.equal(options[0].init.credentials, "omit");
});

test("bound session lookup and rotating refresh stay on their canonical origin and same account", async () => {
  const storage = new Map();
  const paths = [];
  const auth = originAuth({
    readSession: async (base) => storage.get(base),
    writeSession: async (base, record, expected) => {
      if (expected && storage.get(base)?.refresh_token !== expected) return false;
      storage.set(base, record);
      return true;
    },
    fetchApi: async (base, path, options) => {
      paths.push([base, path]);
      if (path.endsWith("/refresh")) return Response.json(session(user, "renewed"));
      if (options.headers.get("authorization") === "Bearer fixture-access-new") {
        return new Response(null, { status: 401 });
      }
      return new Response(null, { status: 204 });
    },
  });
  await auth.saveAuthenticated(origin, session(user, "new"));
  assert.deepEqual(await auth.sessionIdentity(origin), { user_id: user, role: "MINE_OPERATOR" });
  await assert.rejects(auth.sessionIdentity(alternate), /хадгалсан нэвтрэлт/);
  await assert.rejects(auth.authorizedFetch(origin, "/api/v1/lots/" + lot, {}, secondUser), /хэрэглэгчээр/);
  const responses = await Promise.all([
    auth.authorizedFetch(origin, "/api/v1/lots/" + lot, {}, user),
    auth.authorizedFetch(origin, "/api/v1/lots/" + lot, {}, user),
  ]);
  assert.ok(responses.every((response) => response.status === 204));
  assert.equal(paths.filter(([, path]) => path.endsWith("/refresh")).length, 1);
  assert.ok(paths.every(([base]) => base === origin));
});

test("CSV locally handles BOM, quoted/multiline records, mapping edits and exact weights", () => {
  const input = "\uFEFF" + csvHeader + "\r\n"
    + '"W,""B""\r\n2",1234УБА,10.250,5.250,5.000,2028-02-29T08:00:00+08:00,MV-4321\r\n'
    + "BAD,9876МММ,10.000,2.000,5.000,2026-02-29T08:00:00+08:00,MV-4321\r\n"
    + "not-enough-columns\r\n";
  assert.deepEqual(inspectCsv(input).columns, COLUMNS);
  const checked = validateCsv(input, mapping);
  assert.equal(checked.review_rows[0].values.ticket_no, 'W,"B"\r\n2');
  assert.deepEqual(checked.review_rows.map((r) => r.row_index), [2, 4, 5]);
  assert.deepEqual(checked.error_rows.map(({ code }) => code), [
    "INVALID_UTC_TIMESTAMP", "MASS_BALANCE_MISMATCH", "CSV_COLUMN_COUNT_MISMATCH",
  ]);
  const edited = validateCsv(input, mapping, new Map([[4, { net_kg: "8.000", weighed_at_utc: "2026-02-28T08:00:00Z" }]]));
  assert.equal(edited.error_rows.length, 1);
  assert.match(errorCsv(edited.error_rows), /CSV_COLUMN_COUNT_MISMATCH/);
  assert.throws(() => validateCsv(csvHeader + '\n"unterminated', mapping), /CSV хэлбэр/);
  const boundary = csvRow.replace("5.000,2026", "4.000,2026");
  assert.equal(validateCsv(csvHeader + "\n" + boundary, mapping).error_rows.length, 0);
  assert.equal(validateCsv(csvHeader + "\n" + boundary.replace("4.000", "3.999"), mapping).error_rows[0].code, "MASS_BALANCE_MISMATCH");
  assert.equal(validateCsv(csvHeader + "\n" + csvRow.replace("5.000", "05.000"), mapping).error_rows[0].code, "INVALID_WEIGHT");
});

test("local outbox persists the exact bound lot; invalid batches do not block later valid work", async () => {
  const first = { ...row(firstId), payload_json: "not-json" };
  const second = row(secondId);
  const third = row(thirdId);
  assert.throws(() => boundBatch(second, alternate, user), /BINDING/);
  assert.throws(() => boundBatch(second, origin, secondUser), /BINDING/);
  const calls = [];
  const result = await syncWeighbridge([first, second, third], {
    origin, owner: user,
    send: async (payload) => {
      calls.push(payload.batch_id);
      assert.equal(payload.lot_id, lot);
      if (payload.batch_id === secondId) return Response.json({ code: "WEIGHBRIDGE_LICENSE_MISMATCH" }, { status: 422 });
      return Response.json({
        batch_id: payload.batch_id, lot_id: lot, lot_ids: [lot], imported: 1, duplicates: 0, batch_jcs_sha256: "d".repeat(64),
      }, { status: 201 });
    },
    settle: async (...args) => calls.push(args),
    progress: () => {},
  });
  assert.deepEqual(calls, [
    [firstId, "ERROR_NEEDS_ACTION", "INVALID_LOCAL_BATCH"], secondId,
    [secondId, "ERROR_NEEDS_ACTION", "WEIGHBRIDGE_LICENSE_MISMATCH"], thirdId,
    [thirdId, "SYNCED_SERVER", null],
  ]);
  assert.deepEqual(result, { completed: 3, synced: 1, duplicates: 0, invalid: 2 });
  let settled = false;
  await assert.rejects(syncWeighbridge([third], {
    origin, owner: user,
    send: async () => Response.json({ batch_id: thirdId, lot_id: "unbound" }),
    settle: async () => { settled = true; },
    progress: () => {},
  }), /RECEIPT_MISMATCH/);
  assert.equal(settled, false);
});

test("SQLite v2 migration quarantines legacy bytes and enforces immutable exact binding", () => {
  const schema = readFileSync(new URL("../../desktop/src-tauri/src/lib.rs", import.meta.url), "utf8")
    .match(/sql: r#"([\s\S]*?)"#/)[1];
  const upgrade = readFileSync(new URL("../../desktop/src-tauri/migrations/0002_bind_weighbridge.sql", import.meta.url), "utf8");
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(schema);
    db.prepare("insert into weighbridge_outbox values(?,?,?,?)").run(firstId, "original-bytes", "QUEUED_LOCAL", "t");
    db.exec(upgrade);
    const legacy = db.prepare("select * from weighbridge_outbox where id=?").get(firstId);
    assert.equal(legacy.state, "ERROR_NEEDS_ACTION");
    assert.equal(legacy.payload_json, "original-bytes");
    assert.equal(legacy.last_error, "LOT_BINDING_REQUIRED");
    assert.equal(legacy.lot_id, null);
    assert.throws(() => db.prepare("update weighbridge_outbox set lot_id=? where id=?").run(lot, firstId));
    const insert = db.prepare(
      "insert into weighbridge_outbox(id,payload_json,state,created_at_utc,api_origin,lot_id,mv_license,owner_user_id) values(?,?,'QUEUED_LOCAL','t',?,?,?,?)",
    );
    assert.throws(() => insert.run(secondId, "{}", origin, lot, "MV-4321", user));
    db.prepare("insert into weighbridge_lot_cache values(?,?,?,?,?,?)").run(origin, lot, user, "test lot", "MV-4321", "t");
    assert.throws(() => insert.run(secondId, "{}", origin, lot, "MV-4321", secondUser));
    insert.run(secondId, "{}", origin, lot, "MV-4321", user);
    assert.throws(() => db.prepare("update weighbridge_outbox set payload_json='[]' where id=?").run(secondId));
    db.prepare("update weighbridge_outbox set state='SYNCED_SERVER' where id=?").run(secondId);
    assert.throws(() => db.prepare("update weighbridge_outbox set state='QUEUED_LOCAL' where id=?").run(secondId));
  } finally {
    db.close();
  }
});
