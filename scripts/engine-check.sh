#!/usr/bin/env bash
# The engine's check (docs/plans/engine-refactor-implementation-steps.md, Commands).
#
#   scripts/engine-check.sh fast   fmt, build, tests (unit and contract), generated types, rules
#   scripts/engine-check.sh full   fast, then clippy at the S0 warning ceiling and pnpm typecheck
#
# One line per stage; a failing stage prints its first 40 lines and stops the check. Run cargo
# work that shares a target directory through scripts/agent-check.sh with AGENT_CHECK_LOCK.
set -uo pipefail
cd "$(dirname "$0")/.."
mode=${1:-}
case "$mode" in fast | full) ;; *) echo "usage: scripts/engine-check.sh fast|full" >&2; exit 64 ;; esac
# cargo runs from src-tauri so its .cargo/config.toml applies, as in scripts/gen-types.sh: the
# same environment means no rebuild between stages, and ts-rs writes where the interface reads.
baselines=docs/progress/engine-refactor/baselines.json
out=$(mktemp)
trap 'rm -f "$out"' EXIT

# stage <name> <command...>: runs quietly; on failure prints the first 40 lines and exits.
stage() {
  local name=$1
  shift
  if (case "$1" in cargo) cd src-tauri ;; esac; "$@") >"$out" 2>&1; then
    return 0
  fi
  echo "$name: FAILED"
  head -n 40 "$out"
  echo "engine-check: FAILED at $name"
  exit 1
}

stage fmt cargo fmt --manifest-path Cargo.toml --all -- --check && echo "fmt: ok"
stage build cargo build --manifest-path Cargo.toml --quiet && echo "build: ok"
stage tests cargo test --manifest-path Cargo.toml -q
passed=$(awk '/^test result:/ { for (i = 1; i <= NF; i++) if ($i ~ /^passed/) n += $(i - 1) } END { print n + 0 }' "$out")
echo "tests: $passed passed"
stage contract cargo test --manifest-path Cargo.toml --test contract -q && echo "contract: ok"
stage types pnpm --silent gen:types:check && echo "types: ok"
stage rules scripts/engine-rules.sh && echo "rules: ok"

if [ "$mode" = full ]; then
  ceiling=$(jq -r '.clippy' "$baselines")
  # Clippy's own exit is 0 with warnings; the ratchet is the count.
  stage clippy cargo clippy --manifest-path Cargo.toml --message-format=short --quiet
  warnings=$(grep -c ': warning: ' "$out" || true)
  if [ "$warnings" -gt "$ceiling" ]; then
    echo "clippy: FAILED ($warnings warnings, ceiling $ceiling)"
    grep ': warning: ' "$out" | head -n 40
    echo "engine-check: FAILED at clippy"
    exit 1
  fi
  echo "clippy: $warnings/$ceiling warnings"
  stage typecheck pnpm --silent typecheck && echo "typecheck: ok"
fi
echo "engine-check: ok"
