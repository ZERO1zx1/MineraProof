# `frontend/src/components/` — Industrial Web UI/UX Design System (Pool 6 · v7.0)

## 1. Typography, LCH Theming & WCAG 2.2 Accessibility
- **Fonts:** `Inter` (UI/body) + `JetBrains Mono` (hashes/IDs) + `font-variant-numeric: tabular-nums` on every numeric/timestamp column ([Linear UI Redesign](https://linear.app/now/how-we-redesigned-the-linear-ui); [MDN font-variant-numeric](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/font-variant-numeric)).
- **Contrast & Color-Blind Safety (WCAG 2.2):** Normal text **≥ 4.5:1**, large text & borders/focus rings **≥ 3:1** (SC 1.4.11). Never encode status by color alone (SC 1.4.1): pair color + uppercase label + geometric icon (`[✓] APPROVE`, `[⏸] HOLD`, `[✕] BLOCK`) ([WAI SC 1.4.1](https://www.w3.org/WAI/WCAG21/Understanding/use-of-color.html)).
- **React Portals in Dark Mode:** Explicitly pass dark theme class & elevated surface tokens to dialogs/popovers rendered in portals ([Palantir Slate](https://palantir.com/docs/foundry/slate/concepts-styles/)).

## 2. High-Density Tables, Revision Diff & Export Decision Gate
- **Tables:** **TanStack Table** + **TanStack Virtual** (`position: sticky` headers, pinned left ID + right action columns, 32–36px compact density toggle).
- **2-Column Revision Diff (`Rev.0 → Rev.1`):** Side-by-side aligned rows with "Show changed fields only" toggle, `−` (removed/strikethrough), `+` (added), `~` (modified delta in `tabular-nums`), and truncated SHA-256 hashes in headers.
- **7-Column Hash-Chained Audit Log:** `Seq #` | `Timestamp (UTC)` | `Actor & Role` | `Action` | `Target / Lot ID` | `Prev → Entry Hash` | `Chain Status (LINKED/GENESIS/BROKEN_CHAIN)` + expandable canonical JSON drawer.
- **Export Decision Gate Ergonomics:** Asymmetric friction — `APPROVE` requires pre-flight checklist + confirmation modal; `HOLD` opens mandatory structured reason selector; `BLOCK` uses high-contrast danger + octagon icon + mandatory note.

## 3. Client-Side 1-Byte PDF Tamper Verifier (Web Crypto Worker)
- Hash locally via `File.arrayBuffer()` + `crypto.subtle.digest('SHA-256', buf)` inside a **Web Worker** (0 bytes uploaded; guard `window.isSecureContext && crypto?.subtle` and warn >250 MB; check `%PDF-` magic bytes) ([MDN SubtleCrypto](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/digest)).
- **3 Distinct Visual States:** `VERIFIED` (green + shield, exact match & active) vs. `TAMPERED` (red + octagon, side-by-side expected vs. computed hash, locks `APPROVE`) vs. `VOIDED` (amber/slate stripe + ban icon: *"Bytes match historical record, superseded by Rev.N"*).

## 4. MapLibre GL JS v6 + Next.js App Router (No Hydration Crashes)
- Use **vanilla `maplibre-gl` v6** inside a `'use client'` component with `useRef` + `useEffect` (`return () => map.remove()` for React 19 StrictMode; avoid `react-map-gl` StrictMode bugs) ([MapLibre Docs](https://maplibre.org/maplibre-gl-js/docs/)).
- Call `setWorkerUrl(new URL('maplibre-gl/dist/maplibre-gl-worker.mjs', import.meta.url).toString())` and import `maplibre-gl/dist/maplibre-gl.css`. Center Ömnögovi at `[104.25, 43.0]` (`[lon, lat]`), layering `fill`+`line` concessions → `LineString` routes → WebGL `circle` checkpoints.
