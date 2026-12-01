.PHONY: setup check dev-api dev-api-demo dev-web dev-parser dev-ai dev-anchor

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
	PYTHONPATH=backend/ai-assistant .venv/bin/pytest backend/ai-assistant/tests

dev-api:
	node scripts/dev-api.mjs

dev-api-demo:
	env -u DATABASE_URL APP_MODE=demo API_BIND=127.0.0.1:8080 cargo run -p mineraproof-api-gateway

dev-web:
	MINERAPROOF_ALLOW_LOOPBACK_HTTP=true npm --workspace frontend run dev -- --hostname 127.0.0.1

dev-parser:
	.venv/bin/uvicorn app.main:app --app-dir backend/doc-parser --host 127.0.0.1 --port 8090

dev-ai:
	.venv/bin/uvicorn app.main:app --app-dir backend/ai-assistant --host 127.0.0.1 --port 8091

dev-anchor:
	cargo run -p mineraproof-chain-anchor --bin mineraproof-chain-anchor

