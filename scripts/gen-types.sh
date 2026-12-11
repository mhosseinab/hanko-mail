#!/usr/bin/env bash
# Writes src/backend/generated.ts from the engine's Rust types (ts-rs, during `cargo test`).
# With --check: fails when the file in the tree differs from what the engine generates now.
set -euo pipefail
cd "$(dirname "$0")/.."
out=src/backend/generated.ts
before=$(mktemp)
trap '[ -f "$out" ] || cp "$before" "$out"; rm -f "$before"' EXIT
[ -f "$out" ] && cp "$out" "$before"
rm -f "$out"
# Run from src-tauri: its .cargo/config.toml sets where ts-rs writes.
(cd src-tauri && cargo test --lib export_bindings --quiet >/dev/null)
if [ "${1:-}" = "--check" ] && ! diff -q "$before" "$out" >/dev/null; then
  diff -u "$before" "$out" | head -40
  cp "$before" "$out"
  echo "src/backend/generated.ts is stale: run pnpm gen:types and commit it." >&2
  exit 1
fi
echo "wrote $out"
