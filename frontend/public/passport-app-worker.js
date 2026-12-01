/* Never cache passport records, API responses, auth or verification results. */
const STATIC_CACHE = "mineraproof-public-static-v1";
const ASSETS = ["/passport-offline-pdf.js", "/pdf-hash-worker.js"];

function offlinePage(verify) {
  return `<!doctype html><html lang="mn"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>MineraProof</title>
<style>body{margin:0;background:#0b0f17;color:#edf2f7;font:1rem system-ui;line-height:1.6}
main{max-width:34rem;margin:5vh auto;padding:1.5rem}a{color:#ffca70}label{display:block}output{display:block;overflow-wrap:anywhere;margin:1rem 0}</style></head>
<body><main><h1>Холболт алга</h1><p>Паспорт болон тайлангийн одоогийн төлөвийг бүртгэлээс уншиж чадсангүй. Хүчинтэй эсэх нь тодорхойгүй.</p>
${verify ? `<p>PDF-ийн SHA-256-ийг төхөөрөмж дээрээ тооцож болно. Хэш дангаараа тайланг батлахгүй.</p>
<label for="offline-pdf">Төхөөрөмж дээрээ шалгах PDF</label><input id="offline-pdf" type="file" accept=".pdf,application/pdf">
<output id="offline-result" for="offline-pdf" role="status"></output><script src="/passport-offline-pdf.js" defer></script>`
 : '<p><a href="/verify">PDF-ийн SHA-256-ийг оффлайнаар тооцох</a></p>'}
<p><a href="">Холбогдоод дахин оролдох</a></p></main></body></html>`;
}

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(STATIC_CACHE).then((cache) =>
    cache.addAll(ASSETS.map((url) => new Request(url, { cache: "reload" })))
  ).then(() => self.skipWaiting()));
});
self.addEventListener("activate", (event) => {
  event.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((key) =>
    key.startsWith("mineraproof-public-static-") && key !== STATIC_CACHE
  ).map((key) => caches.delete(key)))).then(() => self.clients.claim()));
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin) return;

  if (!url.search && ASSETS.includes(url.pathname) &&
      ((url.pathname === "/passport-offline-pdf.js" && request.destination === "script") ||
       (url.pathname === "/pdf-hash-worker.js" && request.destination === "worker"))) {
    event.respondWith(caches.open(STATIC_CACHE).then((cache) => cache.match(url.pathname))
      .then((cached) => cached ?? fetch(request)));
    return;
  }

  if (request.mode !== "navigate" || !(/^\/(?:passport-app|verify)\/?$/.test(url.pathname) ||
      /^\/passport\/(?:MN-[A-Z]{2}-\d{4}-\d{4}|MV-\d{4,18})\/?$/i.test(url.pathname))) return;

  event.respondWith(fetch(request, { cache: "no-store" }).catch(() => new Response(offlinePage(
    /^\/verify\/?$/.test(url.pathname),
  ), {
    status: 503,
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'; script-src 'self'; worker-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'",
    },
  })));
});
