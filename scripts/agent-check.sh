#!/usr/bin/env bash
# Run one check for an agent: the full output goes to a log file, stdout gets a digest.
#
#   scripts/agent-check.sh <label> <command> [args...]
#
# On success prints `<label>: exit 0, log <path>, <last non-empty log line>` (e.g. the test
# tally). On failure prints `<label>: exit <n>, <k> failing lines, log <path>`, then the first
# 40 lines that look like failures, or the last 40 lines when none match. Exits with the
# command's own exit code — never pipe this script into tail/head.
#
# AGENT_CHECK_DIR      where logs go (default: .claude/agent-check-logs in this checkout, which git
#                      ignores; ${TMPDIR:-/tmp}/agent-check outside a checkout)
# AGENT_CHECK_LOCK     run the command under `flock` on this file — the lock S0 declared for a
#                      shared heavy job (a mobile build, a database-backed suite). Never take the
#                      same lock again inside the command: the inner flock would wait forever.
# AGENT_CHECK_PATTERN  extended regex for "failure-looking" lines (default below).
set -uo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: agent-check.sh <label> <command> [args...]" >&2
  exit 2
fi

label=$1
shift
top=$(git rev-parse --show-toplevel 2>/dev/null)
dir=${AGENT_CHECK_DIR:-${top:+$top/.claude/agent-check-logs}}
dir=${dir:-${TMPDIR:-/tmp}/agent-check}
mkdir -p "$dir"
log=$(mktemp "$dir/${label//[^A-Za-z0-9_.-]/_}.XXXXXX.log")

if [ -n "${AGENT_CHECK_LOCK:-}" ]; then
  if ! command -v flock >/dev/null 2>&1; then
    echo "$label: exit 127, AGENT_CHECK_LOCK set but flock is not installed" >&2
    exit 127
  fi
  flock "$AGENT_CHECK_LOCK" "$@" >"$log" 2>&1
else
  "$@" >"$log" 2>&1
fi
code=$?

if [ "$code" -eq 0 ]; then
  echo "$label: exit 0, log $log, $(grep -v '^[[:space:]]*$' "$log" | tail -n 1)"
  exit 0
fi

pattern=${AGENT_CHECK_PATTERN:-'FAILED|ERROR|[Ee]rror:|[1-9][0-9]* failed|Traceback|AssertionError|panicked at|FAIL:'}
count=$(grep -cE "$pattern" "$log")
echo "$label: exit $code, $count failing lines, log $log"
if [ "$count" -gt 0 ]; then
  grep -E "$pattern" "$log" | head -n 40
else
  tail -n 40 "$log"
fi
exit "$code"
