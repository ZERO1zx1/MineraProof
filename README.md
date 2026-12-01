# MineraProof

Offline-first critical minerals and carbon passport for Mongolia. This repository contains the production-oriented implementation derived from the v9.1 engineering context in `context/`, `architecture/`, and the per-module specification files.

## Implemented

- Rust workspace: RFC 8785 JCS, domain-separated Ed25519 strict verification, AES-256-GCM envelope encryption, revision/finality FSM, PostgreSQL-backed Axum API, admin DID/user provisioning and key rotation, two-party contract signing, role projection, optimistic offline sync conflict detection, and hash-chain audit verification/export.
- PostgreSQL/Supabase migration: empty production DB, 6-role RLS, security-invoker views, append-only triggers, transaction-scoped advisory-lock audit append, and one-time first-admin bootstrap.
- Next.js portal: seven-section public landing, real public passport lookup, HttpOnly-cookie BFF auth, 6 functional role workbenches, and a zero-upload Web Worker PDF verifier for current, superseded, mismatched and void reports.
- FastAPI internal parser: raw PDF SHA-256, `%PDF-` / `%%EOF` / ByteRange shadow checks, weighbridge CSV partial validation, EPCIS 2.0 and EMRT 2.11 export adapters.
- Flutter/Tauri clients: zero-secret configuration, secure mobile login/session, QR passport scan, Android Ed25519 device provisioning and signed GPS submission, Drift atomic lot/outbox storage, sync conflict state, Tauri remote approval, SQL/Stronghold/HTTP plugins, and least-privilege capability declaration.
- Solidity anchor contract, deterministic synthetic fixtures, Docker Compose, and CI gates.

No production records or credentials are embedded in source. Synthetic fixtures are isolated and marked `is_synthetic: true`; production executable defaults fail closed.

## Quick start

Requirements for the bundled launcher: Docker Compose, `curl`, `openssl`, and `unzip`. Host-side development additionally needs Node 24+, Rust 1.100+, and Python 3.12+.

```bash
./mineraproof up
```

`./mineraproof up` starts PostgreSQL, the Rust API, parser, AI boundary, and Next.js portal as one local stack. It runs migrations `0001`–`0013` and keeps PostgreSQL data in a named Docker volume.

Open `http://127.0.0.1:3000`. The production database starts empty by design. Use the one-time `BOOTSTRAP_TOKEN` from the server-side `.env` at `/setup`, then provision organizations/users at `/key-setup` and log in at `/login`.

For a non-demo rollout, follow the [production acceptance checklist (MN)](docs/PRODUCTION_ACCEPTANCE_MN.md).
It covers signed sample custody, driver route assessment, buyer review, the public passport, and chain finality.

For a quick public demo, run `./mineraproof demo` and open `http://127.0.0.1:13000/`. Choose the sample passport or try all four PDF checks without restarting the server. After building the images, rehearse offline with `./mineraproof demo --no-build`. Stop with `./mineraproof demo-down`. See the [Mongolian web demo guide](docs/WEB_DEMO_MN.md).

Useful launcher commands:

```bash
./mineraproof status
./mineraproof logs
./mineraproof down
```

For host-side development, run `./mineraproof env` and start the local database:

```bash
docker compose --env-file .env -f infra/compose.yaml up -d --wait postgres
```

Run components in separate terminals:

```bash
make dev-api
make dev-parser
make dev-ai
make dev-web
```

`make dev-api` reads the local `.env` and uses the host ports for PostgreSQL, the parser, and the AI service. With no local configuration or exported database URL, it starts the isolated demo. Use `make dev-api-demo` to select that mode explicitly. Run either the host processes or the full Compose stack when using the default ports.

For Tauri, run `npm ci` and `npm run build:desktop` from the repository root.
The build copies the desktop app and MapLibre assets from the frontend workspace
into `desktop/dist`. Desktop Cargo builds also run this step.

The bundled Compose web service enables local HTTP for loopback. For an HTTPS
deployment behind a proxy, set `MINERAPROOF_WEB_ORIGIN` to the public HTTPS
origin if the proxy rewrites the host.

`make dev-anchor` requires `DATABASE_DIRECT_URL` and funded chain credentials in the process environment.

For the container stack, supply `.env` and run:

```bash
docker compose --env-file .env -f infra/compose.yaml up --build
```

Enable the credential-gated Alloy relayer with `docker compose --env-file .env -f infra/compose.yaml --profile anchor up --build` after supplying the chain variables from `.env.example`.

## Secret boundary

Only `NEXT_PUBLIC_API_BASE_URL`, `NEXT_PUBLIC_TURNSTILE_SITE_KEY`, `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY`, and optional `NEXT_PUBLIC_MAPTILER_KEY` are allowed in browser builds. Flutter accepts only the public API URL and publishable key at build time. Resend, SendSMS.mn, Gemini, KMS, database, bootstrap, JWT private, and chain wallet keys are server-only values listed in `.env.example`.

The external-key adapters intentionally fail closed until those values are supplied; no secret value is required to build or run the automated checks.

## Verification

```bash
cargo test --workspace
npm run test:contract
npm run build && npm run test:web && npm run lint
.venv/bin/pytest backend/doc-parser/tests
```

See `docs/RELEASE_VALIDATION_MN.md` for the integrated operator check and `docs/DRIVER_GPS_MN.md` for GPS setup. See `tests/security/README.md` for the executable mapping of the security gates and `context/00_MASTER_CONTEXT.md` for the original architecture lock.
