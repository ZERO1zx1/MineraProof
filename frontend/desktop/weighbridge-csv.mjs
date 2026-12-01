export const COLUMNS = Object.freeze([
  "ticket_no", "truck_plate", "gross_kg", "tare_kg", "net_kg", "weighed_at_utc", "mv_license",
]);
export const MAX_CSV_BYTES = 5 * 1024 * 1024;
export const MAX_BATCH_ROWS = 5000;
export const MV_LICENSE = /^MV-[0-9]{4,}$/;
const MAX_CSV_ROWS = 20_000;
const MAX_CSV_COLUMNS = 256;
const MAX_MILLI = (1n << 127n) - 1n;
const encoder = new TextEncoder();

function records(text, onlyHeader = false) {
  if (text.startsWith("\uFEFF")) text = text.slice(1);
  let field = "", fields = [], quoted = false, closed = false;
  let line = 1, start = 1, seen = false;
  const output = [];
  const fail = () => { throw new Error(`CSV хэлбэр буруу байна · мөр ${start}.`); };
  function addField() {
    if (fields.length >= MAX_CSV_COLUMNS) throw new Error("CSV 256-аас олон баганатай байна.");
    fields.push(field);
    field = "";
    closed = false;
  }
  function finishRecord() {
    if (seen || fields.length) {
      addField();
      output.push({ row_index: start, fields });
      if (output.length > MAX_CSV_ROWS + 1) throw new Error("CSV-г 20,000 хүртэл мөртэй хэсгүүдэд хуваана уу.");
    }
    fields = [];
    field = "";
    closed = false;
    seen = false;
  }
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === "\u0000") fail();
    const newline = ch === "\r" || ch === "\n";
    if (quoted) {
      if (ch === '"') {
        if (text[i + 1] === '"') field += text[++i];
        else { quoted = false; closed = true; }
      } else {
        field += ch;
        if (newline) {
          if (ch === "\r" && text[i + 1] === "\n") field += text[++i];
          line++;
        }
      }
      continue;
    }
    if (newline) {
      finishRecord();
      if (onlyHeader && output.length) return output;
      if (ch === "\r" && text[i + 1] === "\n") i++;
      start = ++line;
      continue;
    }
    seen = true;
    if (ch === ",") addField();
    else if (closed) fail();
    else if (ch === '"') {
      if (field) fail();
      quoted = true;
    } else field += ch;
  }
  if (quoted) fail();
  finishRecord();
  return output;
}

function header(rows) {
  const columns = rows[0]?.fields;
  if (rows[0]?.row_index !== 1 || !columns?.length || columns.some((column) => !column.trim())
      || new Set(columns).size !== columns.length) {
    throw new Error("CSV-ийн эхний мөрд давхцаагүй, хоосон биш баганын нэр хэрэгтэй.");
  }
  return columns;
}

function parseKg(value) {
  if (!/^(?:0|[1-9][0-9]{0,38})(?:\.[0-9]{1,3})?$/.test(value)) return null;
  const [whole, rest = ""] = value.split(".");
  const kg = BigInt(whole) * 1000n + BigInt(rest.padEnd(3, "0"));
  return kg <= MAX_MILLI ? kg : null;
}

function hasTimestamp(value) {
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.\d{1,9})?(Z|[+-]\d{2}:\d{2})$/.exec(value);
  if (!match) return false;
  const [year, month, day, hour, minute, second] = match.slice(1, 7).map(Number);
  if (!year || month < 1 || month > 12 || day < 1 || hour > 23 || minute > 59 || second > 59) return false;
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  const lastDay = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
  const offset = match[7];
  return day <= lastDay && (offset === "Z" || (Number(offset.slice(1, 3)) <= 23 && Number(offset.slice(4)) <= 59));
}

export function rowErrors(row, index) {
  const errors = [];
  const fail = (column, code, message) => errors.push({ row_index: index, column, code, message });
  if (!row || typeof row !== "object" || COLUMNS.some((key) => typeof row[key] !== "string")) {
    fail("", "INVALID_WEIGHBRIDGE_ROW", "Жинлэлтийн мөр бүрэн биш байна.");
    return errors;
  }
  if (!row.ticket_no.trim() || encoder.encode(row.ticket_no).length > 64) {
    fail("ticket_no", "INVALID_TICKET_NO", "Тасалбарын дугаар 1–64 байт байна.");
  }
  if (!/^(?:[0-9]{4}[А-ЯӨҮ]{3}|[0-9]{2}-[0-9]{2}[А-ЯӨҮ]{2,3})$/u.test(row.truck_plate.toUpperCase())) {
    fail("truck_plate", "INVALID_MN_PLATE", "Монгол улсын тээврийн хэрэгслийн дугаар оруулна уу.");
  }
  if (!MV_LICENSE.test(row.mv_license)) fail("mv_license", "INVALID_MV_LICENSE", "MV- болон дор хаяж 4 цифр шаардлагатай.");
  if (!hasTimestamp(row.weighed_at_utc)) fail("weighed_at_utc", "INVALID_UTC_TIMESTAMP", "UTC эсвэл цагийн зөрүүтэй огноо оруулна уу (жишээ: 2026-12-01T09:00:00+08:00).");
  const masses = ["gross_kg", "tare_kg", "net_kg"].map((column) => {
    const value = parseKg(row[column]);
    if (value === null) fail(column, "INVALID_WEIGHT", "Эерэг буюу тэг, бутархай 3 хүртэл оронтой тоо байна.");
    return value;
  });
  const [gross, tare, net] = masses;
  if (gross !== null && tare !== null && gross <= tare) fail("gross_kg", "GROSS_NOT_GREATER_THAN_TARE", "Нийт жин хоосон жингээс их байна.");
  if (net === 0n) fail("net_kg", "INVALID_WEIGHT", "Цэвэр жин тэгээс их байна.");
  if (masses.every((v) => v !== null)) {
    const difference = gross - tare - net;
    if (difference < -1000n || difference > 1000n) fail("net_kg", "MASS_BALANCE_MISMATCH", "Нийт жин - хоосон жин нь цэвэр жингээс 1 кг-аас их зөрөхгүй.");
  }
  return errors;
}

export function inspectCsv(text) {
  return { columns: header(records(text, true)), required_columns: COLUMNS };
}

export function validateCsv(text, mapping, edits = new Map()) {
  const parsed = records(text);
  const columns = header(parsed);
  const chosen = COLUMNS.map((key) => mapping[key]);
  if (new Set(chosen).size !== COLUMNS.length || chosen.some((name) => !columns.includes(name))) {
    throw new Error("Талбар бүрд давхцахгүй багана сонгоно уу.");
  }
  const indexes = chosen.map((name) => columns.indexOf(name));
  const errors = [], review = [];
  const remaining = new Map(edits);
  for (const { row_index, fields } of parsed.slice(1)) {
    if (fields.length !== columns.length) {
      errors.push({ row_index, column: "", code: "CSV_COLUMN_COUNT_MISMATCH", message: "Мөрийн баганын тоо гарчигтай таарахгүй байна." });
      review.push({ row_index, values: null });
      continue;
    }
    const changes = remaining.get(row_index) ?? {};
    if (Object.keys(changes).some((field) => !COLUMNS.includes(field))) throw new Error("CSV мөрийн засвар буруу байна.");
    remaining.delete(row_index);
    const values = Object.fromEntries(COLUMNS.map((key, i) => [key, (changes[key] ?? fields[indexes[i]]).trim()]));
    review.push({ row_index, values });
    errors.push(...rowErrors(values, row_index));
  }
  if (remaining.size) throw new Error("CSV мөрийн засвар эх файлтай таарахгүй байна.");
  return { error_rows: errors, review_rows: review };
}

export function errorCsv(errors) {
  const escape = (val) => `"${String(val).replaceAll('"', '""')}"`;
  return "\uFEFFrow_index,column,code,message\r\n"
    + errors.map((item) => [item.row_index, item.column, item.code, item.message].map(escape).join(",")).join("\r\n")
    + "\r\n";
}
