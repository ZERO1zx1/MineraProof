# MineraProof strict full-scan report

## Executive result

The core Rust, web, Solidity, and document-parser validation paths pass locally.
The strict scan is not fully green because the desktop Tauri check fails on a
source asset format, and Flutter/Dart tooling is unavailable for the mobile
gate. Source tracing also found seven static risks that need product-owner review.

- Confirmed validation failure: Tauri rejects desktop/src-tauri/icons/32x32.png
  because it is RGB, not RGBA.
- Passing core checks: Rust format, Clippy, workspace tests (24 tests), web
  lint, web tests (2), Next production build, Solidity compilation, npm audit,
  parser tests (5), parser/AI compileall, Docker Compose configuration, and the
  client secret scan.
- Static risks: permissive .env mode, UI/server decimal precision mismatch,
  mobile cleartext default, mobile refresh-token state propagation, web remote
  login CSP, and desktop frontend packaging drift.
- Boundary risk: internal parser/AI HTTP routes have no service authentication,
  although the checked Compose file binds them to loopback.

No application source fix was applied because this request was a scan only.
The local test environment now contains an ignored .venv and installed
frontend/build artifacts used to complete the checks.

## Scope and evidence

- Scan date: 2026-11-30, Asia/Ulaanbaatar.
- Source inventory: 237 files reported by rg --files, excluding generated
  dependency/build directories.
- Git metadata is absent, so branch/diff provenance could not be verified.
- .env was not opened or printed. Only its metadata was inspected.
- docker compose --env-file .env -f infra/compose.yaml config --quiet passed.
- No live database, external provider, physical NFC/NTAG device, deployed
  environment, or browser session was exercised.
- No deep external research was performed.

## Validation matrix

| Area | Command | Result |
|---|---|---|
| Rust format | cargo fmt --all -- --check | PASS |
| Rust lint | cargo clippy --workspace --all-targets -- -D warnings | PASS |
| Rust tests | cargo test --workspace | PASS; 24 tests passed |
| Web dependencies | npm ci | PASS; 413 packages audited, no vulnerabilities |
| Web lint | npm run lint | PASS |
| Web tests | npm run test:web | PASS; 1 file, 2 tests |
| Web production build | npm run build | PASS; Next.js 16.4.6 |
| Solidity | npm run test:contract | PASS; solc 0.8.30 |
| npm audit | npm audit --omit=dev --audit-level=high | PASS; 0 vulnerabilities |
| Parser/AI syntax | python3 -m compileall -q backend/doc-parser/app backend/ai-assistant/app | PASS |
| Parser tests | .venv/bin/pytest backend/doc-parser/tests | PASS; 5 passed, 1 deprecation warning |
| Desktop format | cargo fmt --manifest-path desktop/src-tauri/Cargo.toml -- --check | PASS |
| Desktop dependency check | cargo check --manifest-path desktop/src-tauri/Cargo.toml | BLOCKED by F-001 |
| Client secret scan | CI-equivalent rg scan over frontend/mobile/desktop | PASS |
| Mobile | Flutter analyze/test/debug APK | NOT RUN; flutter and dart are absent |

The first parser command using the host interpreter reported that pytest was
not installed. The declared parser test extra was then installed into the
ignored local .venv, and the same suite passed.

## Findings

### F-001 Tauri icon is not RGBA

- Location          : desktop/src-tauri/icons/32x32.png:?; failure surfaced at desktop/src-tauri/src/lib.rs:40
- Severity          : MEDIUM
- Class             : TEST FAILURE
- Root Cause proven : file reports the 32x32 PNG as 8-bit RGB, while tauri::generate_context!() requires an RGBA icon.
- Root Cause hypoth.: None; the compiler diagnostic identifies the exact asset and format.
- Confidence        : 1.0
- Impact            : Scope=desktop compilation | Blast=all Tauri checks/builds using this icon | Timing=every desktop build | Recovery=re-encode or replace the icon
- Reproduce         :

    cargo check --manifest-path desktop/src-tauri/Cargo.toml

- Fix               :

    magick desktop/src-tauri/icons/32x32.png -alpha on -define png:color-type=6 /tmp/mineraproof-32x32-rgba.png && mv /tmp/mineraproof-32x32-rgba.png desktop/src-tauri/icons/32x32.png

- Re-validate       :

    cargo check --manifest-path desktop/src-tauri/Cargo.toml

- Expected / Actual : desktop dependency check completes / proc macro panics with icon .../32x32.png is not RGBA
- Status            : BLOCKED
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : cargo fmt passed, but cargo check failed after compiling the Tauri stack with the exact diagnostic above; file desktop/src-tauri/icons/32x32.png reports 8-bit/color RGB.
- Boundary Note     : This is a local asset/build failure, not evidence of a production runtime failure.

### F-002 Server environment file is group/world readable

- Location          : .env:?
- Severity          : MEDIUM
- Class             : UNKNOWN
- Root Cause proven : The file mode is 0644, while mineraproof generates .env with mode 0600; infra/compose.yaml loads it as server configuration.
- Root Cause hypoth.: The file may contain database, JWT, OTP, KMS, or provider credentials. Its contents were deliberately not read.
- Confidence        : 0.96
- Impact            : Scope=local host credential confidentiality | Blast=any local account/process with read access | Timing=immediate | Recovery=restrict mode and rotate any exposed credentials
- Reproduce         :

    stat -c '%A %a %n' .env

- Fix               :

    chmod 600 .env

- Re-validate       :

    test "$(stat -c '%a' .env)" = 600

- Expected / Actual : 600 / observed 644
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : stat returned -rw-r--r-- 644 .env; the launcher's generated-file path uses 0600.
- Boundary Note     : No secret value was exposed by this scan, and no remote leakage was established.

### F-003 Lot form advertises four decimal places that the API rejects

- Location          : frontend/src/components/role-portal.tsx:137-143,178; backend/api-gateway/src/lib.rs:516-517,970-992; backend/database/migrations/0011_production_integrity.sql:89-93
- Severity          : MEDIUM
- Class             : UNKNOWN
- Root Cause proven : The form uses step=0.0001 and placeholder 22.3500, while the API and database canonical decimal grammar allow at most three fractional digits and return INVALID_NET_WEIGHT.
- Root Cause hypoth.: Users following the displayed precision will submit values such as 22.3500 and receive a 422 response.
- Confidence        : 0.98
- Impact            : Scope=mine-operator lot creation | Blast=any entry using four fractional digits | Timing=at form submission | Recovery=align the UI with the API or deliberately expand the backend/database contract
- Reproduce         :

    rg -n 'step="0.0001"|22\.3500|INVALID_NET_WEIGHT|digits\.len\(\) > 3' frontend/src/components/role-portal.tsx backend/api-gateway/src/lib.rs backend/database/migrations/0011_production_integrity.sql

- Fix               : Local edit at frontend/src/components/role-portal.tsx:178: change the placeholder to 22.350 and the step to 0.001, or change all signed/API/database validators together to support four decimals.
- Re-validate       :

    npm run lint && npm run build && cargo test --workspace

- Expected / Actual : displayed input precision matches accepted precision / displayed 22.3500 can fail the server's three-digit grammar
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : The UI posts the raw net_weight_t field at lines 137-143; the API checks is_canonical_decimal at lines 516-517, whose fraction rule rejects more than three digits.
- Boundary Note     : This was established by static contract tracing; an authenticated browser submission was not run.

### F-004 Mobile refreshes tokens without updating the active bearer state

- Location          : mobile/lib/services/api_service.dart:167-180,192-209,221-239; active screen state at mobile/lib/screens/home_screen.dart:43,102-137
- Severity          : MEDIUM
- Class             : UNKNOWN
- Root Cause proven : The API service retries with a refreshed access token and writes it to secure storage, but the caller's _accessToken remains the expired token unless it goes through the separate sync path.
- Root Cause hypoth.: Multiple expired-session actions can repeatedly rotate refresh tokens, and concurrent stale callers can race on refresh-token rotation.
- Confidence        : 0.88
- Impact            : Scope=mobile authenticated workflows | Blast=expired sessions and concurrent requests | Timing=access-token expiry | Recovery=login or a successful refresh; code should propagate the new token to in-memory state
- Reproduce         :

    rg -n -C 3 '_refreshAccessToken|_accessToken|_postJson|_getJson' mobile/lib/services/api_service.dart mobile/lib/screens/home_screen.dart

- Fix               : Local edit: make authenticated service calls return the refreshed token (or centralize token state in ApiService) and update HomeScreen._accessToken whenever a refresh occurs; add a regression test for an expired bearer token.
- Re-validate       : cd mobile && flutter analyze && flutter test; include an expired-token refresh regression test.
- Expected / Actual : refreshed access token is the active caller token / only secure storage and the retry request receive the refreshed token
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : _postJson and _getJson assign a local refreshed token; _refreshAccessToken writes storage; _login stores the original token in _accessToken.
- Boundary Note     : Flutter was unavailable, so this was not executed on an emulator or device.

### F-005 Web remote login WebSocket is outside the Next CSP

- Location          : frontend/next.config.ts:7-21; frontend/src/components/login-form.tsx:61-69; default deployment value infra/compose.yaml:72-79
- Severity          : MEDIUM
- Class             : UNKNOWN
- Root Cause proven : The login form creates a WebSocket to NEXT_PUBLIC_API_BASE_URL, but the web CSP connect-src permits only self and Cloudflare; the Compose default places the API at http://localhost:8080 while the page is served at localhost:3000.
- Root Cause hypoth.: The remote-login flow will be blocked by the browser CSP in the normal web deployment unless the API is same-origin proxied.
- Confidence        : 0.94
- Impact            : Scope=web remote-login flow | Blast=all deployments with a separate API origin | Timing=when the user starts desktop challenge login | Recovery=use a same-origin proxy or allow the exact configured API/WebSocket origin
- Reproduce         :

    rg -n 'connect-src|new WebSocket|NEXT_PUBLIC_API_BASE_URL' frontend/next.config.ts frontend/src/components/login-form.tsx infra/compose.yaml

- Fix               : Local edit: derive an explicit, environment-specific API origin and add only its https/wss (and an explicitly scoped local http/ws for development) to connect-src, or proxy the WebSocket through the web origin.
- Re-validate       : npm run build, then exercise remote login in a browser with the deployed origin.
- Expected / Actual : WebSocket handshake is permitted / a separate API WebSocket is excluded by connect-src
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : login-form.tsx:67-68 builds the WebSocket URL from the API base; next.config.ts:18 has no API or WebSocket origin.
- Boundary Note     : Browser enforcement was not exercised in this scan.

### F-006 Desktop frontend packaging is not connected to the frontend build

- Location          : desktop/src-tauri/tauri.conf.json:6-10; frontend/next.config.ts:1-6; .github/workflows/ci.yml:61-68; desktop/dist/index.html:1-6
- Severity          : MEDIUM
- Class             : UNKNOWN
- Root Cause proven : Tauri consumes desktop/dist, but the frontend config has no static export/copy step and CI runs only desktop Rust format/check; the checked-in desktop/dist is a separate standalone artifact.
- Root Cause hypoth.: Frontend changes can pass web CI without being reflected in desktop output, and desktop packaging can ship an older UI.
- Confidence        : 0.91
- Impact            : Scope=desktop release artifact | Blast=desktop users | Timing=every release unless dist is manually regenerated | Recovery=regenerate from a deterministic source and verify in CI
- Reproduce         :

    rg -n 'frontendDist|output:|next export|tauri.*build' desktop/src-tauri/tauri.conf.json frontend/next.config.ts .github/workflows/ci.yml desktop/src-tauri/README.md && find desktop/dist -maxdepth 1 -type f -printf '%f\n' | sort

- Fix               : Add a deterministic desktop frontend build/copy step, document its source of truth, and run that step plus a Tauri packaging check in CI before release.
- Re-validate       : npm run build followed by the documented desktop dist generation and cargo check --manifest-path desktop/src-tauri/Cargo.toml.
- Expected / Actual : desktop output is generated from the current frontend / Tauri points at a separately maintained desktop/dist
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : tauri.conf.json points to ../dist; next.config.ts only sets images.unoptimized; CI does not build or package Tauri.
- Boundary Note     : The current desktop check is additionally blocked by F-001.

### F-007 Internal parser and AI routes rely on network isolation

- Location          : backend/doc-parser/app/main.py:108-115; backend/ai-assistant/app/main.py:120-124,173-184; infra/compose.yaml:49-66
- Severity          : LOW
- Class             : UNKNOWN
- Root Cause proven : The internal endpoints do not require an application-level service credential; access control is delegated to deployment network boundaries.
- Root Cause hypoth.: A production deployment that exposes these ports or places an untrusted workload on the service network could invoke parsing or AI-costing endpoints.
- Confidence        : 0.87
- Impact            : Scope=internal service trust boundary | Blast=uploaded documents, AI/provider cost, and service availability | Timing=when network exposure occurs | Recovery=remove public exposure or add service authentication
- Reproduce         :

    rg -n '@app\.(post|get)\("/internal|ports:' backend/doc-parser/app/main.py backend/ai-assistant/app/main.py infra/compose.yaml

- Fix               : Keep the services on a private network with no host port, and add a short-lived shared service credential or mTLS between the API gateway and each internal service.
- Re-validate       : docker compose --env-file .env -f infra/compose.yaml config --quiet plus an authenticated internal-service integration test.
- Expected / Actual : only the API gateway can invoke internal services / route handlers accept requests without service authentication
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : The checked Compose file binds parser and AI ports to 127.0.0.1, which reduces current exposure but does not establish the production deployment boundary.
- Boundary Note     : No remote exposure was claimed; this is a defense-in-depth finding.

### F-008 EPCIS export hard-codes the timezone offset

- Location          : backend/doc-parser/app/main.py:163-176
- Severity          : LOW
- Class             : UNKNOWN
- Root Cause proven : The exporter serializes payload.event_time but always writes eventTimeZoneOffset as +08:00.
- Root Cause hypoth.: Events supplied with another timezone will carry a contradictory EPCIS timestamp/offset pair.
- Confidence        : 0.95
- Impact            : Scope=EPCIS compliance export | Blast=events outside the fixed offset | Timing=export generation | Recovery=regenerate affected exports after correcting the offset logic
- Reproduce         :

    rg -n 'event_time|eventTimeZoneOffset' backend/doc-parser/app/main.py

- Fix               : Local edit: derive the offset from payload.event_time.utcoffset() or normalize the event to UTC and emit the matching Z/offset representation.
- Re-validate       : .venv/bin/pytest backend/doc-parser/tests plus a timezone-specific export regression test.
- Expected / Actual : exported offset matches the event timestamp / every event is labeled +08:00
- Status            : STATIC-RISK
- Proposed by      : ai-agent
- Confirmed by      : PENDING
- Evidence          : Lines 169 and 174 serialize the input time, while line 175 supplies a fixed offset.
- Boundary Note     : This is a data-correctness risk; no external EPCIS consumer was contacted.

## Unverified boundaries and next actions

1. Re-encode desktop/src-tauri/icons/32x32.png as RGBA, then rerun the Tauri
   check and a real packaging build.
2. Install the pinned Flutter toolchain and run flutter pub get, flutter
   analyze, flutter test, and the debug APK build on an emulator/device.
3. Start the local Compose stack only when runtime validation is authorized;
   exercise migrations, readiness, parser/AI calls, and the browser login flow
   with non-production test credentials.
4. Verify Supabase, KMS, Gemini, chain-anchor, TLS, and deployment settings in
   their actual connected environments.
5. Restore Git metadata or provide a repository checkout if a diff/branch audit
   is required.
