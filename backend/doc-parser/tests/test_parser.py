import base64

from fastapi.testclient import TestClient

from app.main import app, validate_pdf_bytes

client = TestClient(app)


def minimal_pdf(body: bytes = b"BT (synthetic assay) Tj ET") -> bytes:
    return b"%PDF-1.7\n1 0 obj<< /Type /Catalog >>endobj\n" + body + b"\n%%EOF\n"


def test_pdf_hash_matches_raw_bytes():
    pdf = minimal_pdf()
    first = validate_pdf_bytes(pdf)
    tampered = pdf.replace(b"assay", b"Assay", 1)
    second = validate_pdf_bytes(tampered)
    assert first.sha256 != second.sha256


def test_rejects_appended_shadow_tail():
    response = client.post(
        "/internal/validate-pdf",
        files={"file": ("shadow.pdf", minimal_pdf() + b"2 0 obj<< /Root 9 0 R >>endobj", "application/pdf")},
    )
    assert response.status_code == 422
    assert response.json()["detail"]["code"] == "PDF_SHADOW_ATTACK_DETECTED"


def test_weighbridge_partial_import_and_error_csv():
    csv_text = "ticket_no,truck_plate,gross_kg,tare_kg,net_kg,weighed_at_utc,mv_license\nT-1,1234УБА,22000,8000,14000,2026-11-29T10:00:00Z,MV-123456\nT-2,BAD,100,200,999,not-a-date,XV-1\n"
    response = client.post("/internal/validate-weighbridge-csv", json={"csv_text": csv_text})
    assert response.status_code == 200
    payload = response.json()
    assert len(payload["valid_rows"]) == 1
    assert len(payload["error_rows"]) >= 4
    assert b"INVALID_MN_PLATE" in base64.b64decode(payload["error_csv_b64"])


def test_weighbridge_rejects_exponents_and_excess_precision():
    csv_text = "ticket_no,truck_plate,gross_kg,tare_kg,net_kg,weighed_at_utc,mv_license\nT-1,1234УБА,2.2e4,8000,14000,2026-11-29T10:00:00Z,MV-123456\nT-2,1234УБА,22000.0001,8000,14000,2026-11-29T10:00:00Z,MV-123456\n"
    response = client.post("/internal/validate-weighbridge-csv", json={"csv_text": csv_text})
    assert response.status_code == 200
    assert len(response.json()["valid_rows"]) == 0
    assert all(error["code"] == "INVALID_WEIGHT" for error in response.json()["error_rows"])


def test_weighbridge_inspects_and_maps_site_columns():
    url = "/internal/validate-weighbridge-csv"
    source = "\ufeffPlate,Ticket,Total,Tare,Net,Time,Licence\n1234УБА,T-1,22000,8000,14000,2026-11-29T10:00:00Z,MV-123456\n1234УБА,T-2\n"
    header_response = client.post(url, json={"csv_text": source, "inspect_headers": True})
    assert header_response.status_code == 200
    header = header_response.json()
    assert header["columns"][:2] == ["Plate", "Ticket"]
    mapping = dict(zip(header["required_columns"], ["Ticket", "Plate", "Total", "Tare", "Net", "Time", "Licence"]))

    result = client.post(url, json={"csv_text": source, "column_map": mapping})
    assert result.status_code == 200
    assert result.json()["valid_rows"][0]["ticket_no"] == "T-1"
    assert result.json()["error_rows"][0]["row_index"] == 3
    assert result.json()["error_rows"][0]["code"] == "CSV_COLUMN_COUNT_MISMATCH"

    mapping["tare_kg"] = "Total"
    result = client.post(url, json={"csv_text": source, "column_map": mapping})
    assert result.status_code == 422
    assert result.json()["detail"]["code"] == "INVALID_CSV_COLUMN_MAP"


def test_weighbridge_review_revalidates_an_edited_csv_record():
    url = "/internal/validate-weighbridge-csv"
    source = (
        "ticket_no,truck_plate,gross_kg,tare_kg,net_kg,weighed_at_utc,mv_license\n"
        "\"T-1\nline two\",1234УБА,22000,8000,14000,2026-11-29T10:00:00Z,MV-123456\n"
        "T-2,BAD,22000,8000,14000,2026-11-29T10:00:00Z,MV-123456\n"
    )
    request = {"csv_text": source, "include_review_rows": True}
    first = client.post(url, json=request).json()
    assert [row["row_index"] for row in first["review_rows"]] == [2, 4]
    assert first["review_rows"][1]["values"]["truck_plate"] == "BAD"
    assert len(first["valid_rows"]) == 1

    response = client.post(url, json={**request, "row_edits": {"4": {"truck_plate": "5678УБА"}}})
    assert response.status_code == 200
    corrected = response.json()
    assert corrected["valid_rows"][1]["truck_plate"] == "5678УБА"
    assert corrected["error_rows"] == []
    assert first["valid_rows"][0] == corrected["valid_rows"][0]

    response = client.post(url, json={**request, "row_edits": {"3": {"truck_plate": "5678УБА"}}})
    assert response.status_code == 422
    assert response.json()["detail"]["code"] == "INVALID_CSV_ROW_EDIT"


def test_epcis_never_invents_live_data():
    response = client.post(
        "/internal/export-epcis",
        json={
            "lot_code": "MN-CU-2026-0001",
            "event_time": "2026-11-29T10:00:00+08:00",
            "biz_step": "shipping",
            "disposition": "in_transit",
            "quantity_t": "22.3500",
            "read_point": "urn:mineraproof:mine:synthetic",
            "is_synthetic": True,
        },
    )
    assert response.status_code == 200
    event = response.json()["epcisBody"]["eventList"][0]
    assert event["mineraproof:isSynthetic"] is True
    assert event["quantityList"][0]["quantity"] == "22.3500"
