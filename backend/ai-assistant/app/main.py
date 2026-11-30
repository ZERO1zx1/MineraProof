from __future__ import annotations

import base64
import hashlib
import json
import os
import asyncio
import uuid
from typing import Annotated, Any, Literal

import httpx
from fastapi import FastAPI, File, HTTPException, UploadFile
from pydantic import BaseModel, Field

app = FastAPI(title="MineraProof AI assistant", docs_url=None, redoc_url=None)


class ComplianceQuestion(BaseModel):
    question: str = Field(min_length=3, max_length=2000)
    lot_context: dict[str, Any] = Field(default_factory=dict)


class AssayField(BaseModel):
    key: str = Field(min_length=1, max_length=100)
    label: str = Field(min_length=1, max_length=200)
    value: str | None = Field(default=None, max_length=500)
    unit: str | None = Field(default=None, max_length=50)
    page_number: int = Field(ge=1, le=10_000)
    box_2d: tuple[float, float, float, float] | None = None
    status: Literal["OK", "AMBER_WARNING", "USER_CONFIRMED"] = "OK"
    warning_reason: str | None = Field(default=None, max_length=500)


class AssayExtraction(BaseModel):
    extracted_fields: list[AssayField] = Field(max_length=500)


def api_key() -> str:
    value = os.environ.get("GEMINI_API_KEY", "")
    if not value:
        raise HTTPException(503, detail={"code": "AI_NOT_CONFIGURED"})
    return value


async def gemini_generate(model: str, body: dict[str, Any]) -> dict[str, Any]:
    async with httpx.AsyncClient(timeout=120) as client:
        response = await client.post(
            f"https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent",
            headers={"x-goog-api-key": api_key(), "content-type": "application/json"},
            json=body,
        )
    if response.status_code >= 400:
        raise HTTPException(502, detail={"code": "AI_UPSTREAM_ERROR", "status": response.status_code})
    return response.json()


async def upload_gemini_file(data: bytes, display_name: str) -> tuple[str, str]:
    headers = {
        "x-goog-api-key": api_key(),
        "X-Goog-Upload-Protocol": "resumable",
        "X-Goog-Upload-Command": "start",
        "X-Goog-Upload-Header-Content-Length": str(len(data)),
        "X-Goog-Upload-Header-Content-Type": "application/pdf",
        "content-type": "application/json",
    }
    async with httpx.AsyncClient(timeout=120) as client:
        started = await client.post(
            "https://generativelanguage.googleapis.com/upload/v1beta/files",
            headers=headers,
            json={"file": {"display_name": display_name}},
        )
        if started.status_code >= 400 or not started.headers.get("x-goog-upload-url"):
            raise HTTPException(502, detail={"code": "AI_FILE_UPLOAD_START_FAILED"})
        uploaded = await client.post(
            started.headers["x-goog-upload-url"],
            headers={
                "x-goog-api-key": api_key(),
                "X-Goog-Upload-Offset": "0",
                "X-Goog-Upload-Command": "upload, finalize",
                "content-type": "application/pdf",
            },
            content=data,
        )
        if uploaded.status_code >= 400:
            raise HTTPException(502, detail={"code": "AI_FILE_UPLOAD_FAILED"})
        file_record = uploaded.json().get("file", uploaded.json())
        name = file_record.get("name")
        uri = file_record.get("uri")
        if not isinstance(name, str) or not isinstance(uri, str):
            raise HTTPException(502, detail={"code": "AI_FILE_UPLOAD_RESPONSE_INVALID"})
        for _ in range(30):
            status = await client.get(
                f"https://generativelanguage.googleapis.com/v1beta/{name}",
                headers={"x-goog-api-key": api_key()},
            )
            if status.status_code >= 400:
                break
            state = status.json().get("state")
            if state == "ACTIVE":
                return name, uri
            if state == "FAILED":
                break
            await asyncio.sleep(1)
    raise HTTPException(502, detail={"code": "AI_FILE_PROCESSING_FAILED"})


async def delete_gemini_file(name: str) -> None:
    async with httpx.AsyncClient(timeout=30) as client:
        await client.delete(
            f"https://generativelanguage.googleapis.com/v1beta/{name}",
            headers={"x-goog-api-key": api_key()},
        )


@app.get("/healthz")
def health() -> dict[str, Any]:
    return {"status": "ok", "configured": bool(os.environ.get("GEMINI_API_KEY")), "signing_authority": False}


@app.post("/internal/extract-assay")
async def extract_assay(file: Annotated[UploadFile, File()]) -> dict[str, Any]:
    data = await file.read(50 * 1024 * 1024 + 1)
    if len(data) > 50 * 1024 * 1024 or not data.startswith(b"%PDF-"):
        raise HTTPException(422, detail={"code": "PDF_MUST_BE_VALIDATED_FIRST"})
    model = os.environ.get("GEMINI_EXTRACTION_MODEL", "gemini-3.5-flash-lite")
    schema = AssayExtraction.model_json_schema()
    file_name: str | None = None
    parts: list[dict[str, Any]] = [{
        "text": "Extract assay fields only. Return JSON. Do not approve, sign, infer missing values, or decide export eligibility. Include page_number and normalized box_2d [y0,x0,y1,x1] for every field."
    }]
    if len(data) <= 20 * 1024 * 1024:
        parts.append({"inline_data": {"mime_type": "application/pdf", "data": base64.b64encode(data).decode()}})
    else:
        file_name, file_uri = await upload_gemini_file(data, file.filename or "assay.pdf")
        parts.append({"file_data": {"mime_type": "application/pdf", "file_uri": file_uri}})
    try:
        result = await gemini_generate(model, {
            "contents": [{"parts": parts}],
            "generationConfig": {
                "responseMimeType": "application/json",
                "responseJsonSchema": schema,
                "temperature": 0,
            },
        })
    finally:
        if file_name is not None:
            try:
                await delete_gemini_file(file_name)
            except httpx.HTTPError:
                pass
    try:
        text = result["candidates"][0]["content"]["parts"][0]["text"]
        extraction = AssayExtraction.model_validate(json.loads(text))
    except (KeyError, IndexError, TypeError, ValueError) as error:
        raise HTTPException(502, detail={"code": "AI_SCHEMA_MISMATCH"}) from error
    extracted_fields = [field.model_dump(mode="json") for field in extraction.extracted_fields]
    boxes = [
        {"key": field.key, "page_number": field.page_number, "box_2d": field.box_2d}
        for field in extraction.extracted_fields
        if field.box_2d is not None
    ]
    return {
        "draft_id": str(uuid.uuid4()),
        "pdf_sha256": hashlib.sha256(data).hexdigest(),
        "model": model,
        "requires_human_review": True,
        "signing_authority": False,
        "extracted_fields": extracted_fields,
        "box_2d": boxes,
    }


@app.post("/internal/compliance-question")
async def compliance_question(request: ComplianceQuestion) -> dict[str, Any]:
    model = os.environ.get("GEMINI_COMPLIANCE_MODEL", "gemini-4-hydrogen")
    result = await gemini_generate(model, {
        "contents": [{"parts": [{"text": (
            "Answer from the supplied MineraProof compliance corpus and lot context. "
            "Cite sources, label deferred EU Battery Passport fields as deferred, and never invent formulas.\n\n"
            f"Question: {request.question}\nLot context: {request.lot_context}"
        )}]}],
        "generationConfig": {"temperature": 0.1},
    })
    return {"model": model, "decision_authority": False, "answer": result}

