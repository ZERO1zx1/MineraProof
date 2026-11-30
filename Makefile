.PHONY: setup check dev-api dev-web dev-parser dev-ai dev-anchor

setup:
	npm install
	python3 -m venv .venv
	.venv/bin/pip install -e 'backend/doc-parser[test]'

check:
	cargo test --workspace
	npm run test:contract
	npm run build
	npm run test:web
	npm run lint
	npm audit --audit-level=high
	.venv/bin/pytest backend/doc-parser/tests

dev-api:
	cargo run -p mineraproof-api-gateway

dev-web:
	npm run dev

dev-parser:
	.venv/bin/uvicorn app.main:app --app-dir backend/doc-parser --host 127.0.0.1 --port 8090

dev-ai:
	.venv/bin/uvicorn app.main:app --app-dir backend/ai-assistant --host 127.0.0.1 --port 8091

dev-anchor:
	cargo run -p mineraproof-chain-anchor --bin mineraproof-chain-anchor

