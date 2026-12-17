#!/usr/bin/env bash
# Called by cloud-init.sh. Use an isolated, disposable home, keyring and D-Bus.
set -euo pipefail
binary=$PWD/.cloud/bin/hankomail
[[ -x $binary ]] || { echo "Run scripts/cloud-init.sh first." >&2; exit 1; }

if [[ ${1:-} == run || ${1:-} == smoke ]]; then
  profile=$(mktemp -d "$PWD/.cloud/session.XXXXXXXX")
  trap 'rm -rf -- "$profile"' EXIT
  export HOME=$profile XDG_RUNTIME_DIR=$profile/run
  unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME GNOME_KEYRING_CONTROL
  mkdir -m 700 "$XDG_RUNTIME_DIR"
  if [[ $1 == smoke || -z ${DISPLAY:-} ]]; then
    xvfb-run -a dbus-run-session -- "$0" session "$1"
  else
    dbus-run-session -- "$0" session "$1"
  fi
  exit
fi

[[ ${1:-} == session ]] || exit 2
openssl rand -hex 32 | gnome-keyring-daemon --unlock --components=secrets >/dev/null
gnome-keyring-daemon --start --components=secrets >/dev/null

# Debian's WebKit uses absolute paths for helpers. Map just those paths for this process.
arch=$(gcc -print-multiarch)
usr=$PWD/.cloud/sysroot/usr
command=()
if [[ -x $usr/lib/$arch/webkit2gtk-4.1/WebKitWebProcess ]]; then
  command=(proot -b "$usr/lib/$arch/webkit2gtk-4.1:/usr/lib/$arch/webkit2gtk-4.1")
  if [[ -x $usr/bin/xdg-dbus-proxy ]]; then
    command+=(-b "$usr/bin/xdg-dbus-proxy:/usr/bin/xdg-dbus-proxy")
  fi
fi
# PRoot emulates brk, which can crash the glibc allocator in the graphics stack.
# Use the distribution's mmap-based allocator only for the relocated desktop process.
if (( ${#command[@]} )); then command+=(env LD_PRELOAD=libjemalloc.so.2); fi
export GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1
if [[ $2 == run ]]; then exec "${command[@]}" "$binary"; fi

# A process exit alone cannot prove WebKit rendered the first message list.
HANKOMAIL_TIMING=exit timeout 60s "${command[@]}" "$binary" 2>&1 | tee "$HOME/startup.log"
grep -E 'hankomail-ready-ms [0-9]+' "$HOME/startup.log" >/dev/null || {
  echo "HankoMail did not report a rendered interface." >&2
  exit 1
}
