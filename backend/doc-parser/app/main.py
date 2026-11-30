from __future__ import annotations

import base64
import csv
import hashlib
import io
import json
import re
from datetime import datetime
from decimal import Decimal, InvalidOperation
from typing import Annotated, Any

from fastapi import FastAPI, File, HTTPException, UploadFile
from pydantic import BaseModel, ConfigDict, Field

MAX_PDF_BYTES = 50 * 1024 * 1024
REQUIRED_CSV_COLUMNS = (
    "ticket_no",
    "truck_plate",
    "gross_kg",
    "tare_kg",
    "net_kg",
    "weighed_at_utc",
    "mv_license",
)
MN_PLATE = re.compile(r"^(?:[0-9]{4}[А-ЯӨҮ]{3}|[0-9]{2}-[0-9]{2}[А-ЯӨҮ]{2,3})$")
MV_LICENSE = re.compile(r"^MV-[0-9]{4,}$")
MASS_KG = re.compile(r"^(0|[1-9][0-9]*)(\.[0-9]{1,3})?$")

app = FastAPI(title="MineraProof doc-parser", version="0.1.0", docs_url=None, redoc_url=None)


class PdfValidation(BaseModel):
    model_config = ConfigDict(populate_by_name=True)
    sha256: str
    byte_length: int = Field(alias="byteLength")
    eof_offset: int = Field(alias="eofOffset")
    encrypted: bool


class CsvPayload(BaseModel):
    csv_text: str
    inspect_headers: bool = False
    column_map: dict[str, str] | None = None
    include_review_rows: bool = False
    row_edits: dict[int, dict[str, str]] = Field(default_factory=dict)


class EpcisPayload(BaseModel):
    lot_code: str
    event_time: datetime
    action: str = "OBSERVE"
    biz_step: str
    disposition: str
    quantity_t: str
    read_point: str
    is_synthetic: bool = False


def parse_mass_kg(value: str) -> Decimal:
    """Parse the same canonical decimal grammar enforced by PostgreSQL."""
    normalized = value.strip()
    if not MASS_KG.fullmatch(normalized):
        raise ValueError("invalid mass")
    try:
        return Decimal(normalized)
    except InvalidOperation as error:
        raise ValueError("invalid mass") from error


def validate_pdf_bytes(data: bytes) -> PdfValidation:
    if len(data) > MAX_PDF_BYTES:
        raise HTTPException(413, detail={"code": "PDF_TOO_LARGE"})
    if not data.startswith(b"%PDF-"):
        raise HTTPException(422, detail={"code": "INVALID_PDF"})
    if b"/Encrypt" in data:
        raise HTTPException(422, detail={"code": "ENCRYPTED_PDF_NOT_ALLOWED"})

    eof_matches = list(re.finditer(rb"%%EOF", data))
    if not eof_matches:
        raise HTTPException(422, detail={"code": "INVALID_PDF_EOF"})
    final_eof = eof_matches[-1]
    if data[final_eof.end() :].strip(b"\x00\x09\x0a\x0c\x0d\x20"):
        raise HTTPException(422, detail={"code": "PDF_SHADOW_ATTACK_DETECTED"})

    # Incremental-update PDFs can be valid, but more than one catalog revision is
    # rejected for certification input because the rendered document is ambiguous.
    if len(eof_matches) > 1 and len(re.findall(rb"/Root\s+\d+\s+\d+\s+R", data)) > 1:
        raise HTTPException(422, detail={"code": "PDF_SHADOW_ATTACK_DETECTED"})

    for match in re.finditer(rb"/ByteRange\s*\[\s*(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s*\]", data):
        first_start, first_len, second_start, second_len = map(int, match.groups())
        if first_start != 0 or first_start + first_len > second_start or second_start + second_len > len(data):
            raise HTTPException(422, detail={"code": "INVALID_PDF_BYTE_RANGE"})
        signed_end = second_start + second_len
        if data[signed_end:].strip(b"\x00\x09\x0a\x0c\x0d\x20"):
            raise HTTPException(422, detail={"code": "PDF_SHADOW_ATTACK_DETECTED"})

    return PdfValidation(
        sha256=hashlib.sha256(data).hexdigest(),
        byteLength=len(data),
        eofOffset=final_eof.start(),
        encrypted=False,
    )


@app.get("/healthz")
def health() -> dict[str, str]:
    return {"status": "ok", "service": "mineraproof-doc-parser"}


@app.post("/internal/validate-pdf", response_model=PdfValidation)
async def validate_pdf(file: Annotated[UploadFile, File()]) -> PdfValidation:
    data = await file.read(MAX_PDF_BYTES + 1)
    return validate_pdf_bytes(data)


@app.post("/internal/validate-weighbridge-csv")
def validate_weighbridge_csv(payload: CsvPayload) -> dict[str, Any]:
    source = io.StringIO(payload.csv_text.removeprefix("\ufeff"), newline="")
    reader = csv.reader(source, strict=True)
    try:
        columns = next(reader, [])
    except csv.Error as error:
        raise HTTPException(422, detail={"code": "INVALID_CSV_HEADER"}) from error
    if not columns or any(not column.strip() for column in columns) or len(set(columns)) != len(columns):
        raise HTTPException(422, detail={"code": "INVALID_CSV_HEADER"})
    if payload.inspect_headers:
        return {"columns": columns, "required_columns": REQUIRED_CSV_COLUMNS}

    mapping = payload.column_map
    if mapping is None:
        mapping = {name: name for name in REQUIRED_CSV_COLUMNS}
    if set(mapping) != set(REQUIRED_CSV_COLUMNS) or len(set(mapping.values())) != len(mapping):
        raise HTTPException(422, detail={"code": "INVALID_CSV_COLUMN_MAP"})
    if any(column not in columns for column in mapping.values()):
        raise HTTPException(422, detail={"code": "MISSING_REQUIRED_COLUMNS", "required": REQUIRED_CSV_COLUMNS})
    indexes = {name: columns.index(column) for name, column in mapping.items()}

    valid_rows: list[dict[str, str]] = []
    errors: list[dict[str, Any]] = []
    review_rows: list[dict[str, Any]] = []
    remaining_edits = payload.row_edits.copy()
    while True:
        row_index = reader.line_num + 1
        try:
            values = next(reader)
        except StopIteration:
            break
        except csv.Error as error:
            raise HTTPException(422, detail={"code": "INVALID_CSV_ROW", "row_index": row_index}) from error
        if not values:
            continue
        if len(values) != len(columns):
            errors.append({"row_index": row_index, "column": "", "code": "CSV_COLUMN_COUNT_MISMATCH", "message": "Row must have the same number of columns as the header"})
            if payload.include_review_rows:
                review_rows.append({"row_index": row_index, "values": None})
            continue
        row = {name: values[index].strip() for name, index in indexes.items()}
        edits = remaining_edits.pop(row_index, {})
        if edits.keys() - indexes.keys():
            raise HTTPException(422, detail={"code": "INVALID_CSV_ROW_EDIT", "row_index": row_index})
        row.update({name: value.strip() for name, value in edits.items()})
        if payload.include_review_rows:
            review_rows.append({"row_index": row_index, "values": row})
        row_errors: list[tuple[str, str, str]] = []
        if not 1 <= len(row["ticket_no"]) <= 64:
            row_errors.append(("ticket_no", "INVALID_TICKET_NO", "Ticket number must contain 1 to 64 characters"))
        masses = {}
        for column in ("gross_kg", "tare_kg", "net_kg"):
            try:
                masses[column] = parse_mass_kg(row[column])
            except ValueError:
                row_errors.append((column, "INVALID_WEIGHT", "Weights must be finite decimal values"))
        if len(masses) == 3:
            gross, tare, net = (masses[name] for name in ("gross_kg", "tare_kg", "net_kg"))
            if gross <= tare:
                row_errors.append(("gross_kg", "GROSS_NOT_GREATER_THAN_TARE", "Gross weight must exceed tare"))
            if net <= 0:
                row_errors.append(("net_kg", "INVALID_WEIGHT", "Net weight must be positive"))
            if abs((gross - tare) - net) > Decimal("1"):
                row_errors.append(("net_kg", "MASS_BALANCE_MISMATCH", "gross - tare must equal net within 1 kg"))
        if not MN_PLATE.fullmatch(row.get("truck_plate", "").upper()):
            row_errors.append(("truck_plate", "INVALID_MN_PLATE", "Invalid Mongolian vehicle plate"))
        if not MV_LICENSE.fullmatch(row.get("mv_license", "")):
            row_errors.append(("mv_license", "INVALID_MV_LICENSE", "Expected MV- followed by at least 4 digits"))
        try:
            parsed = datetime.fromisoformat(row.get("weighed_at_utc", "").replace("Z", "+00:00"))
            if parsed.tzinfo is None:
                raise ValueError
        except ValueError:
            row_errors.append(("weighed_at_utc", "INVALID_UTC_TIMESTAMP", "Timestamp must include a UTC offset"))

        if row_errors:
            for column, code, message in row_errors:
                errors.append({"row_index": row_index, "column": column, "code": code, "message": message})
        else:
            valid_rows.append(row)

    if remaining_edits:
        raise HTTPException(422, detail={"code": "INVALID_CSV_ROW_EDIT", "row_index": min(remaining_edits)})
    error_buffer = io.StringIO(newline="")
    writer = csv.DictWriter(error_buffer, fieldnames=("row_index", "column", "code", "message"))
    writer.writeheader()
    writer.writerows(errors)
    return {
        "valid_rows": valid_rows,
        "error_rows": errors,
        "error_csv_b64": base64.b64encode(error_buffer.getvalue().encode()).decode(),
        **({"review_rows": review_rows} if payload.include_review_rows else {}),
    }


@app.post("/internal/export-epcis")
def export_epcis(payload: EpcisPayload) -> dict[str, Any]:
    return {
        "@context": ["https://ref.gs1.org/standards/epcis/epcis-context.jsonld"],
        "type": "EPCISDocument",
        "schemaVersion": "2.0",
        "creationDate": datetime.now().astimezone().isoformat(),
        "epcisBody": {
            "eventList": [
                {
                    "type": "ObjectEvent",
                    "eventTime": payload.event_time.isoformat(),
                    "eventTimeZoneOffset": "+08:00",
                    "epcList": [f"urn:epc:id:giai:mineraproof.{payload.lot_code}"],
                    "action": payload.action,
                    "bizStep": payload.biz_step,
                    "disposition": payload.disposition,
                    "readPoint": {"id": payload.read_point},
                    "quantityList": [{"epcClass": "urn:mineraproof:copper-concentrate", "quantity": payload.quantity_t, "uom": "TNE"}],
                    "mineraproof:isSynthetic": payload.is_synthetic,
                }
            ]
        },
    }


@app.post("/internal/export-emrt")
def export_emrt(payload: dict[str, Any]) -> dict[str, Any]:
    required = ("lot_code", "mineral", "mine_country", "smelter_name")
    missing = [field for field in required if not payload.get(field)]
    if missing:
        raise HTTPException(422, detail={"code": "MISSING_EMRT_FIELDS", "fields": missing})
    return {"schema": "RMI-EMRT-2.11", "rows": [payload]}

