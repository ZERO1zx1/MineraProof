#!/usr/bin/env bash
set -Eeuo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT="${1:-$ROOT_DIR/artifacts/MineraProof-local-production.tar.gz}"
mkdir -p -- "$(dirname -- "$OUTPUT")"

tar \
  --exclude='./.env' \
  --exclude='./.venv' \
  --exclude='./node_modules' \
  --exclude='./target' \
  --exclude='./frontend/.next' \
  --exclude='./mobile/.dart_tool' \
  --exclude='./mobile/build' \
  --exclude='./desktop/src-tauri/target' \
  --exclude='./artifacts/MineraProof-local-production.tar.gz' \
  --exclude='./artifacts/MineraProof-local-production.tar.gz.sha256' \
  -C "$ROOT_DIR" \
  -czf "$OUTPUT" \
  .

sha256sum "$OUTPUT" > "$OUTPUT.sha256"
printf 'Created %s\n' "$OUTPUT"
cat "$OUTPUT.sha256"
