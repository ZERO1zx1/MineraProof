import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig, loadEnv } from 'vite';

const defaultApiBase = 'http://127.0.0.1:8080';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), 'VITE_API_BASE_URL');
  const upstream = new URL(env.VITE_API_BASE_URL || defaultApiBase);
  if (!['http:', 'https:'].includes(upstream.protocol) || upstream.username || upstream.password ||
      upstream.search || upstream.hash || upstream.pathname !== '/') {
    throw new Error('VITE_API_BASE_URL must be an HTTP(S) origin without credentials or a path');
  }

  const proxy = { '/api/v1/': { target: upstream.origin, changeOrigin: true, ws: true } };
  const headers = {
    'Referrer-Policy': 'no-referrer',
    'X-Content-Type-Options': 'nosniff',
    'X-Frame-Options': 'DENY',
  };
  const csp = [
    "default-src 'self'", "script-src 'self'", "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data:", "connect-src 'self'", "object-src 'none'",
    "base-uri 'none'", "frame-ancestors 'none'", "form-action 'self'",
  ].join('; ');

  return {
    plugins: [react(), tailwindcss()],
    // The API origin is a server-side proxy setting. No custom env keys enter the bundle.
    envPrefix: [],
    build: { assetsInlineLimit: 0 },
    server: { host: '127.0.0.1', proxy, headers },
    preview: { host: '127.0.0.1', proxy, headers: { ...headers, 'Content-Security-Policy': csp } },
  };
});
