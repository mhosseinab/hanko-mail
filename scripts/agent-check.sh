#!/usr/bin/env bash
# Runs one labelled check and prints a short digest with the command's real exit code, so a
# loop agent can paste evidence without the full log. When AGENT_CHECK_LOCK names a file, the
# command waits for that lock (flock), so heavy jobs sharing one target directory run one at a
# time across worktrees.
#
#   AGENT_CHECK_LOCK=/tmp/hankomail-cargo.lock scripts/agent-check.sh <label> <command...>
#
# The full log is kept in ${AGENT_CHECK_LOGS:-/tmp/agent-check}/<label>.log.
set -uo pipefail
if [ $# -lt 2 ]; then
  echo "usage: scripts/agent-check.sh <label> <command...>" >&2
  exit 64
fi
label=$1
shift
logs=${AGENT_CHECK_LOGS:-/tmp/agent-check}
mkdir -p "$logs"
log="$logs/$(printf '%s' "$label" | tr -c 'A-Za-z0-9._-' '_').log"
start=$(date +%s)
if [ -n "${AGENT_CHECK_LOCK:-}" ]; then
  # The lock is held for the command's lifetime only; fd 9 closes when the subshell ends.
  ( flock 9; "$@" ) 9>"$AGENT_CHECK_LOCK" >"$log" 2>&1
else
  "$@" >"$log" 2>&1
fi
code=$?
secs=$(( $(date +%s) - start ))
echo "== agent-check [$label] exit=$code ${secs}s: $*"
if [ "$code" -eq 0 ]; then
  tail -n 5 "$log"
else
  grep -nE 'error|ERROR|FAILED|panicked|failed' "$log" | head -n 20
  echo "-- last lines --"
  tail -n 15 "$log"
fi
echo "== log: $log"
exit "$code"
