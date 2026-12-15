#!/bin/sh
# Start (or restart) a local Radicale CalDAV server for the engine's CalDAV test
# (src-tauri/tests/caldav_sync.rs), on 127.0.0.1:5232 over plain http, with an empty
# temporary storage folder. One made-up user: sam@example.com, password "pass".
# Radicale is installed, at the pinned version, into its own virtual environment.
set -e
VERSION=3.9.3
VENV="${HANKOMAIL_RADICALE_VENV:-$HOME/.cache/hankomail-radicale}"
if [ "$("$VENV/bin/radicale" --version 2>/dev/null | tail -n 1)" != "$VERSION" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install --quiet "radicale==$VERSION"
fi
PIDFILE="${TMPDIR:-/tmp}/hankomail-radicale.pid"
if [ -f "$PIDFILE" ]; then
  kill "$(cat "$PIDFILE")" 2>/dev/null || true
  rm -f "$PIDFILE"
fi
DIR=$(mktemp -d "${TMPDIR:-/tmp}/hankomail-radicale.XXXXXX")
mkdir "$DIR/storage"
printf 'sam@example.com:pass\n' > "$DIR/users"
cat > "$DIR/config" <<CONFIG
[server]
hosts = 127.0.0.1:5232
[auth]
type = htpasswd
htpasswd_filename = $DIR/users
htpasswd_encryption = plain
[storage]
filesystem_folder = $DIR/storage
[rights]
type = owner_only
[logging]
level = warning
CONFIG
nohup "$VENV/bin/radicale" --config "$DIR/config" > "$DIR/radicale.log" 2>&1 &
echo $! > "$PIDFILE"
for _ in $(seq 1 50); do
  if python3 -c 'import socket; socket.create_connection(("127.0.0.1", 5232), 1)' 2>/dev/null; then
    echo "Radicale $VERSION on 127.0.0.1:5232 (storage $DIR)"
    exit 0
  fi
  sleep 0.2
done
echo "Radicale did not start; see $DIR/radicale.log" >&2
exit 1
