#!/usr/bin/env bash
# Bootstraps a fresh checkout or worktree for engine work: the desktop libraries the CI engine
# job installs (only when pkg-config cannot find webkit2gtk-4.1), the interface's packages (the
# type check needs them), and the crates. Idempotent; prints one ERROR line and exits non-zero
# when something is missing.
set -uo pipefail
cd "$(dirname "$0")/.."
fail() { echo "ERROR: $*" >&2; exit 1; }

# The package list of the `engine` job in .github/workflows/ci.yml.
packages="libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config"
if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  sudo=""
  [ "$(id -u)" -ne 0 ] && sudo=sudo
  { $sudo apt-get update -qq && $sudo apt-get install -y -qq $packages; } >/dev/null 2>&1 \
    || fail "could not install the desktop libraries: $packages"
  pkg-config --exists webkit2gtk-4.1 || fail "webkit2gtk-4.1 still not found by pkg-config"
fi
for tool in cargo pnpm jq python3 flock; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
pnpm install --frozen-lockfile --silent >/dev/null 2>&1 || fail "pnpm install --frozen-lockfile failed"
cargo fetch --manifest-path src-tauri/Cargo.toml --quiet >/dev/null 2>&1 || fail "cargo fetch failed"
echo "engine-init: ok"
