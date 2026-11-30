from fastapi.testclient import TestClient

from app import main


client = TestClient(main.app)
URL = "/internal/compliance-question"


def test_compliance_requires_indexed_corpus(monkeypatch):
    monkeypatch.delenv("GEMINI_COMPLIANCE_FILE_SEARCH_STORE", raising=False)
    response = client.post(URL, json={"question": "Which evidence is missing?"})
    assert response.status_code == 503
    assert response.json()["detail"]["code"] == "COMPLIANCE_CORPUS_NOT_CONFIGURED"


def test_compliance_returns_provider_citations_and_withholds_uncited_text(monkeypatch):
    monkeypatch.setenv("GEMINI_COMPLIANCE_FILE_SEARCH_STORE", "fileSearchStores/test")
    annotations = [
        {"type": "file_citation", "file_name": "Synthetic rulebook", "page_number": 3},
    ]

    async def provider_stub(body):
        assert body["tools"] == [{"type": "file_search", "file_search_store_names": ["fileSearchStores/test"]}]
        assert body["store"] is False
        return {"steps": [
            {"type": "model_output", "content": [
                {"type": "text", "text": "A signature is missing.", "annotations": annotations},
            ]},
        ]}

    monkeypatch.setattr(main, "gemini_file_search", provider_stub)
    response = client.post(URL, json={"question": "Which evidence is missing?"})
    assert response.status_code == 200
    assert response.json()["status"] == "GROUNDED"
    assert response.json()["decision_authority"] is False
    assert response.json()["citations"] == [{"title": "Synthetic rulebook", "page_number": 3}]

    annotations.clear()
    response = client.post(URL, json={"question": "Which evidence is missing?"})
    assert response.json()["status"] == "INSUFFICIENT_EVIDENCE"
    assert response.json()["answer"] is None
