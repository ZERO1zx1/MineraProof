# MineraProof Desktop App (Tauri v2)

Production desktop client for MineraProof. Rust core + React/Vite UI, private local backend only.

## Security invariants

- **Zero server secrets in binary**: no `DATABASE_URL`, `KMS_KEK_SECRET`, `NFC_SDM_KEY`, `GEMINI_API_KEY`, `RESEND`/`SENDSMS` keys. Only `API_BASE_URL` and Stronghold-stored user session material.
- **Rust-side HTTP only**: backend calls go through `@tauri-apps/plugin-http` / Rust bridge; no browser `fetch()` to backend.
- **Least privilege**: `tauri-plugin-shell` is forbidden; capabilities allow only required plugins and local API origins.
- **Local-safe CSP**: allows `http://127.0.0.1:8080` and `ws://127.0.0.1:8080`; no `upgrade-insecure-requests`.

## Prerequisites

### Arch Linux

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 openssl librsvg libappindicator-gtk3 pcsclite ccid patchelf
sudo systemctl enable --now pcscd.service
# Fallback if WebKit rendering is unstable:
# export WEBKIT_DISABLE_DMABUF_RENDERER=1
```

Rust stable 1.85+ and Node.js 22 LTS are required.

### Windows 10/11

- Microsoft Edge WebView2 Runtime SDK
- Visual Studio C++ Build Tools (MSVC x64)
- Windows Smart Card service (`SCardSvr` / WinSCard API)
- NSIS / WiX for packaging

## Development

```bash
npm install
npm run dev          # UI only (Vite)
npm run tauri dev    # Full Tauri app
```

## Verification

```bash
npm run build        # TypeScript + Vite frontend build
npm run check:rust   # cargo check --manifest-path src-tauri/Cargo.toml
npm run test:rust    # cargo test --manifest-path src-tauri/Cargo.toml
```

## Packaging

```bash
npm run tauri build
```

Arch: `.AppImage` / `.tar.zst`. Windows: `.msi` / `.exe` (NSIS). Publish with `sha256sum` checksum and verify zero-secret binary.
