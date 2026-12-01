/* Never cache passport records, API responses or verification results. */
const OFFLINE = `<!doctype html><html lang="mn"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>MineraProof</title>
<style>body{margin:0;background:#0b0f17;color:#edf2f7;font:1rem system-ui;line-height:1.6}
main{max-width:34rem;margin:5vh auto;padding:1.5rem}a{color:#ffca70}</style></head>
<body><main><h1>Холболт алга</h1><p>Паспорт, тайлангийн шинэ төлөвийг оффлайн үед батлахгүй.</p>
<a href="/passport-app">Дахин оролдох</a></main></body></html>`;

self.addEventListener("install", (event) => event.waitUntil(self.skipWaiting()));
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (
    request.method !== "GET" || request.mode !== "navigate" ||
    url.origin !== self.location.origin || url.pathname !== "/passport-app"
  ) return;
  event.respondWith(fetch(request, { cache: "no-store" }).catch(() => new Response(OFFLINE, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'",
    },
  })));
});
