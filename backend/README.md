# MineraProof Backend

Private-LAN trust anchor for MineraProof: Android 3D passports, the Tauri v2
desktop client and the organization web portal all authenticate against this
single Rust service. It owns mineral-lot revisions, NFC chip verification,
offline sync, PDF integrity decisions and the append-only audit chain.

**Stack:** Rust 1.85+ · Axum 0.8 · SQLx 0.8 · PostgreSQL 17 · rustls (TLS 1.3)
**Deployment:** one binary plus PostgreSQL, no external cloud dependency.

---

## What the service enforces

| Invariant | Implementation |
| :--- | :--- |
| Ed25519 only, no algorithm confusion | Device signatures use `ed25519-dalek` `verify_strict`; JWTs are pinned to `EdDSA` and `alg:none`/HS256 are rejected |
| Canonical signed payloads | RFC 8785 JSON (JCS) over the signed business object; hashes are SHA-256 |
| NTAG 424 anti-cloning | AES-128-CMAC over `SUN_DOMAIN ‖ 0x00 ‖ len(UID) ‖ UID ‖ ctr[3]`, 8-byte truncation, atomic strictly-increasing counter |
| 60-second QR login | One-time challenge with `match_code`, 16-byte nonce, one-use ticket; the match code is never placed in the QR payload |
| Refresh-token reuse detection | Rotation; replaying a consumed refresh token revokes the entire session family |
| Offline sync conflicts | `parent_hash != lots.curr_hash` becomes `409 SYNC_CONFLICT` and is persisted in `sync_conflicts` for two-column diff review |
| Idempotent outbox retries | `idempotency_key` is UNIQUE and retries return the original outcome; reusing a key with a different payload is a conflict |
| 1-byte PDF integrity | Server-side inspection rejects shadow bytes, extra `%PDF` headers, invalid `/ByteRange` and bytes after the final `%%EOF` |
| Irreversible void | `VOIDED` is terminal in both the service layer and a PostgreSQL trigger; approved lots cannot silently reactivate |
| Tamper-evident audit | Length-prefixed SHA-256 hash chain, serialized by a PostgreSQL advisory lock, with UPDATE/DELETE/TRUNCATE blocked by triggers |
| Fail-closed startup | Missing/weak/duplicate secrets, failing KMS self-test, failed migrations or missing TLS in non-local environments abort startup |
| Tenant and role boundaries | Live RBAC re-checked from the database on every request; role-specific gates for revisions, conflicts, export decisions and voiding |

---

## Quick start with Docker

Prerequisites: Docker with the Compose plugin.

```bash
cp .env.example .env
# Recommended before anything beyond a laptop demo: replace both 64-hex
# secrets in .env with `openssl rand -hex 32` output.

docker compose up --build -d
docker compose ps
curl -fsS http://127.0.0.1:8080/api/v1/health
```

The backend applies all migrations on startup and waits for PostgreSQL's
health check before launching. Logs are structured JSON on stdout:

```bash
docker compose logs -f backend
```

The compose file publishes the API and metrics ports on **host loopback only**.
For a private-LAN deployment, change the port bindings or run the binary
directly on the server and enable TLS (see below).

### Services and data

| Service | Image | Purpose |
| :--- | :--- | :--- |
| `backend` | built from `./Dockerfile` | API, WebSockets, migrations |
| `postgres` | `postgres:17-alpine` | durable state and audit chain |

The database volume is named `mineraproof_pgdata`. The container runs as an
unprivileged UID, with a read-only root filesystem and all Linux capabilities
dropped.

```bash
# Open a SQL shell without exposing PostgreSQL on the host.
docker compose exec postgres psql -U mineraproof -d mineraproof

# Stop services but keep data.
docker compose down

# Stop and delete all data (irreversible).
docker compose down -v
```

---

## Local development

1. Start PostgreSQL 17:

   ```bash
   docker run --rm -d --name mineraproof-dev-pg \
     -e POSTGRES_DB=mineraproof \
     -e POSTGRES_USER=mineraproof \
     -e POSTGRES_PASSWORD=4fc41fa02ddc56a4d6e03fc78deb4520 \
     -p 127.0.0.1:5432:5432 \
     postgres:17-alpine
   ```

2. Prepare configuration and run:

   ```bash
   cp .env.example .env
   cargo run
   ```

   `APP_ENV=local` allows plain HTTP on `127.0.0.1:8080`; any other value
   requires TLS 1.3. Migrations run automatically and the KMS self-test must
   pass before the listener is opened.

3. Check it:

   ```bash
   curl -fsS http://127.0.0.1:8080/api/v1/health | jq
   ```

### Tests

Unit tests do not need a database:

```bash
cargo test --lib
```

The five spec integration suites need PostgreSQL. Their shared harness defaults
to a database on port `55432` but accepts `TEST_DATABASE_URL` (or
`DATABASE_URL`):

```bash
docker run --rm -d --name mineraproof-test-pg \
  -e POSTGRES_DB=mineraproof_test \
  -e POSTGRES_USER=postgres \
  -e POSTGRES_PASSWORD=postgres \
  -p 127.0.0.1:55432:5432 \
  postgres:17-alpine

TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55432/mineraproof_test \
  cargo test --all-targets -- --test-threads=4
```

Spec-mandated suites:

| Test binary | Proves |
| :--- | :--- |
| `tests/ntag424_replay_test.rs` | Forged CMACs never advance counters; a replayed counter is reported as a cloned chip |
| `tests/sync_conflict_test.rs` | Stale `parent_hash` returns `409 SYNC_CONFLICT`; idempotent retries are safe; gaps and tampering are rejected |
| `tests/audit_immutability_test.rs` | Append-only triggers block mutation, a forged link is detected, concurrent appends stay contiguous |
| `tests/pdf_void_guard_test.rs` | One-byte/shadow PDF tampering is rejected; `VOIDED` is irreversible at the API and database layers |
| `tests/auth_broker_test.rs` | QR match-code enforcement, single-use tickets, expiry, and refresh-reuse family revocation |

Tests use unique lot codes, contract numbers and audit chain IDs, so the suite
is repeatable against a long-lived database without truncating audit data.

---

## Configuration

All values come from the environment (`.env` is loaded in development).

| Variable | Default | Notes |
| :--- | :--- | :--- |
| `APP_ENV` | `local` | `local`/`test` allow HTTP; anything else requires TLS 1.3 |
| `BIND_ADDR` | `127.0.0.1:8080` | API listener |
| `DATABASE_URL` | — | Required; `postgres://` or `postgresql://` |
| `POSTGRES_PASSWORD` | — | Used by compose only |
| `KMS_KEK_SECRET` | — | Required, 32 bytes hex; wraps NTAG `K_sdm` values |
| `JWT_ED25519_PRIVATE_KEY` | — | Required, 32 bytes hex; independent from the KEK |
| `JWT_ISSUER` / `JWT_AUDIENCE` | `mineraproof` / `mineraproof-clients` | Validated on every token |
| `ACCESS_TOKEN_TTL_SECS` | `900` | 60–3600 |
| `REFRESH_TTL_DAYS` | `30` | 1–365 |
| `CHALLENGE_TTL_SECS` | `60` | 30–300; QR login window |
| `TLS_CERT_PATH` / `TLS_KEY_PATH` | empty | Must be set together; required when not local/test |
| `CORS_ALLOWED_ORIGINS` | empty | Comma-separated exact origins; empty = permissive in local, none in production |
| `RATE_LIMIT_ENABLED` | `true` | Disabled automatically under `APP_ENV=test` |
| `METRICS_ENABLED` | `true` | Prometheus recorder |
| `METRICS_ADDR` | `127.0.0.1:9101` | Separate loopback-only listener |
| `MAX_SYNC_BATCH` | `50` | Upper bound on outbox records per push |
| `RUST_LOG` | `info,...` | `tracing` filter |

The loader rejects uniform or all-zero secrets, a KEK equal to the JWT key, and
partial TLS configuration. In production there are no fallback secrets.

Generate material:

```bash
openssl rand -hex 32   # KMS_KEK_SECRET
openssl rand -hex 32   # JWT_ED25519_PRIVATE_KEY
```

---

## TLS 1.3 on a private LAN

The server refuses to start in a non-local environment without a certificate
and key, and the TLS context is built with **TLS 1.3 only**.

```bash
mkdir -p certs
openssl req -x509 -newkey rsa:4096 -sha256 -days 365 -nodes \
  -keyout certs/server.key -out certs/server.crt \
  -subj "/CN=mineraproof.internal" \
  -addext "subjectAltName=DNS:mineraproof.internal,IP:192.168.1.10"

openssl x509 -in certs/server.crt -noout -fingerprint -sha256
```

Then set, for example:

```dotenv
APP_ENV=production
BIND_ADDR=0.0.0.0:8080
TLS_CERT_PATH=/certs/server.crt
TLS_KEY_PATH=/certs/server.key
CORS_ALLOWED_ORIGINS=https://portal.mineraproof.internal
```

Pin the SHA-256 fingerprint in the Android/Tauri clients. Keep the key readable
only by the service account and never commit `certs/` (it is git-ignored).
Clients should trust the organization CA rather than disabling verification.

---

## API surface

All routes are under `/api/v1`. JSON fields are camelCase unless a payload is
explicitly the signed JCS object.

| # | Method & path | Access | Purpose |
| :-: | :--- | :--- | :--- |
| 1 | `WS /auth/remote-ws` · `GET /auth/remote-sse` | Public LAN · 20/min | 60-second QR challenge, WebSocket or SSE ticket push |
| 2 | `POST /auth/remote-login` | One-time ticket · 10/min | Ticket → EdDSA access JWT + refresh token |
| 3 | `POST /auth/nfc-login` | Public · 20/min | USB PC/SC APDU login (UID + CMAC + counter) |
| 4 | `POST /auth/refresh` | Refresh token · 30/min | Rotate tokens; reuse revokes the session family |
| 5 | `GET /sessions` | Authenticated | Active devices for the current passport |
| 6 | `DELETE /sessions/{id}` | Authenticated | Revoke one device session |
| 7 | `POST /mobile/bind` | Invite token · 5/min | Bind Ed25519 key + NTAG 424 UID, return COSE passport |
| 8 | `POST /mobile/nfc/verify` | Authenticated · 30/min | Verify physical chip CMAC and monotonic counter |
| 9 | `WS /mobile/auth/stream` | Mobile session | Push pending desktop/web login requests to the phone |
| 10 | `POST /mobile/auth/approve` | Mobile · 10/min | Approve with 3-digit code + Ed25519 signature |
| 11 | `POST /sync/push` | Authenticated · 60/min | FIFO outbox batch; emits `409 SYNC_CONFLICT` |
| 12 | `GET /sync/pull?cursor=` | Authenticated · 60/min | Cursor delta and revoked-passport CRL |
| 13 | `POST /sync/conflicts/{id}/resolve` | `LAB_AUDITOR` / `ADMIN` / `SECURITY_ADMIN` | Resolve a two-column diff |
| 14 | `GET /lots` | Authenticated | Filtered lot list (`status`, `q`, `limit`, `offset`); returns `items` |
| 15 | `POST /lots/{code}/revisions` | `LAB_AUDITOR` / `WEIGHBRIDGE` | Append a device-signed revision and PDF hash |
| 16 | `POST /verify/pdf-hash` | Public LAN · 30/min | Classify as `VERIFIED` / `SUPERSEDED` / `TAMPERED` / `VOIDED` |
| 17 | `POST /lots/{code}/export-decision` | `CUSTOMS_BUYER` | `APPROVE` / `HOLD` / `BLOCK`; `APPROVE` blocked on `VOIDED` |
| 18 | `GET /audit/verify?chainId=` · `GET /audit/logs?chain_id=` | `SECURITY_ADMIN` / `ADMIN` | Recompute the chain and page the append-only log |
| 19 | `GET /health` | LAN | DB/KMS/audit head and `serverUtc` |

Extensions kept for operations and client onboarding:

| Method & path | Access | Purpose |
| :--- | :--- | :--- |
| `POST /mobile/invites` | `ADMIN` / `SECURITY_ADMIN` | Mint a short-lived, single-use mobile invite |
| `GET /lots/{code}/revisions` | Authenticated | Full `Rev.0 → Rev.N` history, newest first |
| `POST /lots/{code}/revisions/portal` | `WEB` + `LAB_AUDITOR` / `WEIGHBRIDGE` | Server-attested PDF registration for browsers that never hold passport keys |
| `POST /lots/{code}/void` | `ADMIN` / `SECURITY_ADMIN` | Irreversibly void a lot with a reason |
| `GET /metrics` (separate listener) | Host loopback only | Prometheus scrape |

Rate limits are applied per peer IP with `tower_governor`. Behind a loopback
reverse proxy, `X-Forwarded-For` is honored only when the immediate peer is
loopback.

### Authentication

Send the access token on every protected call:

```http
Authorization: Bearer <accessToken>
```

Native WebSocket clients use the same header during the upgrade. Access JWTs
expire after 15 minutes by default; refresh tokens rotate on every use and are
stored only as SHA-256 hashes.

### QR login sequence

1. Desktop opens `WS /api/v1/auth/remote-ws` and optionally sends
   `{"type":"HELLO","desktopFingerprint":"...","targetClient":"DESKTOP"}`.
2. Server returns `type: CHALLENGE` with `jti`, `nonce`, `matchCode`,
   `qrPayload`, `expiresAt` and `ttlSeconds`. The QR payload contains `jti` and
   `nonce` but **not** `matchCode` (anti-quishing).
3. An authenticated phone keeps `WS /api/v1/mobile/auth/stream` open and
   receives `LOGIN_REQUEST`. It scans the QR, the operator reads the 3-digit
   code from the desktop, and the phone calls `POST /mobile/auth/approve` with
   `jti`, `matchCode` and a signature over `jti ‖ nonce ‖ matchCode`.
4. The server verifies `verify_strict`, marks the challenge approved and pushes
   a one-time `ticket` over the desktop WebSocket.
5. Desktop exchanges the ticket at `POST /auth/remote-login`.

Every entry is audited, including match-code mismatches and ticket consumption.

### Signed revisions and sync

A revision payload carries `lotCode`, `revNo`, `parentHash`, `pdfSha256`,
`pdfBytes`, `eofClean`, optional `recordedAt`/`status`/`netWmt`/`truckPlate`,
and a free-form `data` object. The client signs the RFC 8785 canonical bytes of
that object with its bound Ed25519 key and sends:

```json
{
  "records": [
    {
      "idempotencyKey": "0192f0c2-...",
      "payload": { "lotCode": "LOT-2026-0001", "revNo": 1, "parentHash": "000...", "pdfSha256": "...", "pdfBytes": 18432, "eofClean": true, "data": {} },
      "deviceSig": "<base64 64-byte signature over JCS(payload)>",
      "pdfBase64": "<optional raw PDF for server-side inspection>"
    }
  ]
}
```

* The wrapper fields (`idempotencyKey`, `deviceSig`, `pdfBase64`) are not part of
  the signature.
* If `pdfBase64` is present, the server computes its SHA-256 and requires it to
  match `pdfSha256`, while the PDF guard rejects shadow content.
* `parentHash` must equal the server's current `lots.curr_hash`; otherwise the
  server records a conflict and returns `409 SYNC_CONFLICT`.
* Retrying the same `idempotencyKey` with the same payload returns
  `idempotent: true` and the original revision outcome.

The organization web portal never holds a passport device key. Its Lab page
uses `POST /lots/{code}/revisions/portal` with a `WEB` session, the role gate,
and `{pdfSha256, pdfBytes, eofClean, idempotencyKey}`. The server attests that
revision in the same append-only ledger and audit chain; native clients should
keep using the device-signed route above.

NTAG 424 verification expects the 7-byte UID (hex or base64), a 24-bit counter,
and the 8-byte CMAC (base64 or hex). The counter is advanced atomically; a value
that does not strictly increase is treated as a cloned chip and audited.

### PDF verification

`POST /verify/pdf-hash` is available to the public LAN site and is limited to
30 requests per minute per peer IP. It accepts
`{"pdfSha256":"...","lotCode":"optional"}` and returns one of:

* `VERIFIED` — hash belongs to the effective revision and the PDF ended cleanly.
* `SUPERSEDED` — authentic hash from an older revision.
* `TAMPERED` — no registered revision, or a failed integrity record.
* `VOIDED` — the lot carrying the document was irreversibly voided.

The server-side guard checks the `%PDF-` header, exactly one header, the final
`%%EOF` with no trailing byte, and optional `/ByteRange` bounds before accepting
an uploaded document.

---

## Operations

### Health

```bash
curl -fsS http://127.0.0.1:8080/api/v1/health | jq
```

Returns `200` only when the database answers and the KMS self-test passes;
otherwise `503` with `status: degraded`.

### Audit verification

```bash
TOKEN="<SECURITY_ADMIN access token>"
curl -fsS -H "Authorization: Bearer $TOKEN" \
  "http://127.0.0.1:8080/api/v1/audit/verify?chainId=core" | jq
```

`core` holds business events; `security` holds NFC CMAC failures and cloned-chip
detections. Verification is read-only and recomputes every link, so it can run
after a restore to prove continuity.

The portal reads the same chain through
`GET /audit/logs?chain_id=core&limit=200&offset=0`; the response is
`{ "logs": [...] }` in sequence order (newest first) and is restricted to
`SECURITY_ADMIN` / `ADMIN`.

### Metrics

Prometheus is served on its own listener (default `127.0.0.1:9101`) and is
never mounted on the LAN API socket. In compose it binds container loopback and
is published to host loopback only:

```bash
curl -fsS http://127.0.0.1:9101/metrics | head
```

### Backup and recovery

1. Take nightly encrypted `pg_dump` snapshots plus WAL archiving to the LAN NAS.
2. Restore into a clean PostgreSQL 17 instance.
3. Start the backend (migrations are idempotent) and run
   `GET /api/v1/audit/verify` before reopening clients.

Because audit rows reject UPDATE/DELETE/TRUNCATE at the database layer, a
restore cannot "repair" a broken chain by rewriting history; verification will
report the first broken sequence.

---

## Project layout

```text
src/
  main.rs                 TLS 1.3, loopback metrics, graceful shutdown
  lib.rs                  state, migrations, router, CORS, tracing
  config.rs               fail-closed environment loader
  crypto/                 Ed25519 + JCS, COSE passport, NTAG CMAC, KMS envelope, PDF guard
  middleware/             EdDSA JWT, live RBAC, per-IP rate limiting
  services/               audit chain, sessions, QR broker, lots, sync, NFC
  routes/                 auth, mobile, sync, lots, ops handlers
migrations/               0001–0004 schema, triggers and immutability guards
tests/                    five spec integration suites + shared harness
```

`AnchorHook` in `src/extensions/` is the extension point for anchoring lot
hashes into an external chain or ZK proof system without changing the core.

---

## Notes and deliberate choices

* **COSE algorithm id:** the protected header uses `alg = -8` (IANA `EdDSA`).
  The design document's `-19` identifies ECDH-ES and is not valid for Ed25519.
* **SQLx queries are runtime-checked.** This keeps `cargo build` independent of
  a live `DATABASE_URL`; schema correctness is covered by migrations and the
  integration suites.
* **QR fallback:** desktop clients use `WS /auth/remote-ws`. If upgrades are
  blocked, `GET /auth/remote-sse` issues the same challenge as a Server-Sent
  Event stream (`challenge`, `ticket`, `expired`) and the ticket remains
  single-use and 60-second-bound.
* **Single audit chain per database:** use `chainId=core` for business events
  and `chainId=security` for chip/security incidents. Both are verified with the
  same endpoint.
* **Lots are globally keyed by `lotCode`,** matching the design document; role
  and organization checks gate who may mutate them.
