# MineraProof

Private-LAN mineral custody platform. A single Rust/Axum trust anchor owns
mineral-lot revisions, NFC passport verification, offline sync, PDF integrity
decisions and an append-only audit chain. The web portal, Tauri desktop client
and Android passport app all authenticate against that service.

## Repository layout

| Path | Component | Documentation |
| :--- | :--- | :--- |
| `backend/` | Rust 1.85+ · Axum 0.8 · SQLx · PostgreSQL 17 | [`backend/README.md`](backend/README.md) |
| `frontend/` | React + Vite organization portal and public PDF verifier | [`frontend/README.md`](frontend/README.md) |
| `desktop/` | Tauri v2 desktop client (Rust core + React UI) | [`desktop/README.md`](desktop/README.md) |
| `mobile/` | Android 3D passport application | [`mobile/README.md`](mobile/README.md) |

## Quick start

Backend plus PostgreSQL:

```bash
cd backend
cp .env.example .env
# Replace both 64-hex secrets in .env before any real deployment.
docker compose up --build -d
curl -fsS http://127.0.0.1:8080/api/v1/health
```

Web portal:

```bash
cd frontend
npm ci
npm run dev
```

Desktop client:

```bash
cd desktop
npm ci
npm run tauri dev
```

Android: open `mobile/` in Android Studio and follow `mobile/README.md`.
The mobile client currently has known QR-approval and DTO incompatibilities
with the checked-in Axum contract; those are documented in that README.

## Checks

```bash
cd backend && cargo fmt -- --check && cargo test --lib
cd frontend && npm test -- --run && npm run build
cd desktop && npm run build && npm run check:rust
```

The PostgreSQL integration suites require a running database:

```bash
cd backend
TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55432/mineraproof_test \
  cargo test --all-targets -- --test-threads=4
```

## Security model

- Ed25519 device signatures only; JWTs are pinned to `EdDSA`.
- RFC 8785 canonical JSON, SHA-256 hashes and a length-prefixed audit chain.
- NTAG 424 AES-128-CMAC verification with a strictly increasing counter.
- Refresh-token rotation with reuse detection and full session-family revocation.
- Offline sync conflicts are persisted for two-column operator review.
- `VOIDED` lots are terminal in both the service layer and PostgreSQL triggers.
- Fail-closed startup for weak secrets, failed KMS self-tests, failed migrations
  and missing TLS outside local/test environments.

Only `.env.example` files are committed. Never commit real `.env` files,
device keys, TLS private keys or signing keystores.
