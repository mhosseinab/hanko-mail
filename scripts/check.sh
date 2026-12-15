#!/usr/bin/env bash
# The health check of the redesign: stops at the first failing step.
# One line per step. Exit 0 only when every step passes.
set -uo pipefail
cd "$(dirname "$0")/.."
log=$(mktemp)
trap 'rm -f "$log"' EXIT

step() {
  local name=$1; shift
  if "$@" >"$log" 2>&1; then
    echo "pass  $name"
  else
    echo "FAIL  $name"
    tail -n 40 "$log"
    exit 1
  fi
}

has_script() { node -e "process.exit(require('./package.json').scripts?.['$1'] ? 0 : 1)"; }

step "pnpm typecheck" pnpm typecheck
# The engine types need Rust and the desktop's system libraries; CI's interface job has neither.
if command -v cargo >/dev/null && pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  step "pnpm gen:types:check" pnpm gen:types:check
else
  echo "skip  pnpm gen:types:check (no Rust toolchain or webkit2gtk here)"
fi
step "pnpm test" pnpm test
step "update manifest" tests/update-manifest.sh
step "check-ui" node scripts/check-ui.mjs
step "check-engine" node scripts/check-engine.mjs
step "check-hosts" scripts/check-hosts.sh
step "unused exports" node scripts/unused-exports.mjs
if has_script test:ui; then step "pnpm test:ui" pnpm test:ui; else echo "skip  pnpm test:ui (added by R0-3)"; fi
echo "check: ok"
