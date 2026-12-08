# MineraProof Website & Organization Web Portal

Requires Node 22.12+ in the Node 22 line, or a supported newer LTS.

```sh
npm ci
npm run dev
npm test
npm run build
npm run preview
```

Development runs at `http://127.0.0.1:5173`. Set `VITE_API_BASE_URL` in `.env.local` to change the upstream HTTP or HTTPS origin from `http://127.0.0.1:8080`. Vite proxies `/api/v1/` and its WebSocket upgrades to that origin in development and preview. The browser uses same-origin requests and the upstream setting stays on the web server.

Serve `dist/` with an SPA fallback to `index.html` and a same-origin reverse proxy for `/api/v1/` to the private backend. Keep WebSocket upgrades enabled. For example, inside an Nginx server block:

```nginx
root /srv/mineraproof/dist;

location /api/v1/ {
    proxy_pass http://127.0.0.1:8080;
    proxy_http_version 1.1;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection $mineraproof_connection;
    proxy_buffering off;
}

location / {
    try_files $uri $uri/ /index.html;
}
```

In the Nginx `http` block, add `map $http_upgrade $mineraproof_connection { default upgrade; '' close; }`. Use HTTPS on a shared network, and apply the preview CSP from `vite.config.ts` to the static HTML responses. Local HTTP uses bearer authentication without cookies or HTTPS redirects. Browser credentials are kept in memory, so reloading the tab requires a new QR sign-in. Authenticated operations detect revocation immediately on a server rejection, and the visible portal checks every five seconds.

## Backend compatibility

The browser client is wired to the checked-in Axum service for lot listing, revision history, server-attested portal PDF registration, export decisions, audit log reading and verification, session revocation, WebSocket QR login, and the SSE fallback. PDF registry lookup is anonymous and rate-limited per peer IP, so the public verifier queries the live registry.

One client-side protocol gap remains:

- Android QR approval does not yet match Axum. Axum verifies an Ed25519 signature over `jti ‖ nonce(raw bytes) ‖ matchCode`; the current Android client signs the UTF-8 string `jti||nonce` with an EC P-256 `SHA256withECDSA` key. The bind path likewise sends an EC public key where Axum requires a 32-byte Ed25519 key. Web login therefore needs an Android update before phone approval succeeds end to end.

The web portal does not hold a passport device key, so its Lab page uses `POST /api/v1/lots/:code/revisions/portal` with a `WEB` session. Axum records that revision as server-attested in the append-only ledger and audit chain. Native clients should continue to use the device-signed `POST /api/v1/lots/:code/revisions` route. The login response now includes the employee contract number, and Axum enforces the role gates for revisions, export decisions, voiding and the audit log in addition to the portal's client-side routing.
