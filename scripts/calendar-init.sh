#!/usr/bin/env bash
# Makes a worktree of the calendar run ready: dependencies, its own UI test port and the engine's
# system libraries. Idempotent and quiet; prints one ERROR line and exits 1 when a step fails.
#   eval "$(scripts/calendar-init.sh | grep '^export ')"   # sets the two variables in your shell
set -uo pipefail
root=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "ERROR calendar-init: not inside a git checkout"; exit 1; }
cd "$root"

pnpm install --frozen-lockfile >/dev/null 2>&1 \
  || { echo "ERROR calendar-init: pnpm install --frozen-lockfile failed (run it to see why)"; exit 1; }

# A port from 20000 to 29999, kept in this worktree's git directory so a rerun gets the same one.
# A new one starts from a hash of the path and skips a port another worktree has kept or that
# something answers on.
gitdir=$(git rev-parse --absolute-git-dir)
common=$(git rev-parse --path-format=absolute --git-common-dir)
portfile=$gitdir/hankomail-ui-port
taken() {
  grep -qsx "$1" "$common/hankomail-ui-port" "$common"/worktrees/*/hankomail-ui-port \
    || (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null || (exec 3<>"/dev/tcp/::1/$1") 2>/dev/null
}
port=$(cat "$portfile" 2>/dev/null)
if ! [[ "$port" =~ ^2[0-9]{4}$ ]]; then
  crc=$(printf '%s' "$root" | cksum | cut -d' ' -f1)
  for i in $(seq 0 99); do
    port=$((20000 + (crc + i) % 10000))
    taken "$port" || break
  done
  echo "$port" >"$portfile"
fi
echo "UI port $port"
echo "export HANKOMAIL_UI_PORT=$port"
# The main checkout's target directory, shared by every worktree; cargo locks it, so parallel
# builds wait instead of clashing.
echo "export CARGO_TARGET_DIR=$(dirname "$common")/src-tauri/target"

# The packages .github/workflows/ci.yml installs for the engine job.
packages="libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config"
if pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  echo "engine: ready"
  exit 0
fi
apt=""
if command -v apt-get >/dev/null 2>&1; then
  # sudo drops the caller's environment, so the variable is set by env on the far side.
  as_root=""; [ "$(id -u)" = 0 ] || as_root="sudo -n"
  if [ -z "$as_root" ] || sudo -n true 2>/dev/null; then apt="$as_root env DEBIAN_FRONTEND=noninteractive apt-get"; fi
fi
if [ -n "$apt" ] && $apt update -qq >/dev/null 2>&1 \
  && $apt install -y -qq $packages >/dev/null 2>&1 \
  && pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  echo "engine: ready"
else
  echo "engine: NOT RUN (webkit2gtk-4.1 missing)"
fi
exit 0
