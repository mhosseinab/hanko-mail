#!/usr/bin/env bash
# promote-check — the mechanical promotion gate. PASS/FAIL per item; exit 1 on any FAIL.
# Usage: scripts/promote-check.sh <candidate-sha> [--doc-truth PASS|FAIL]
# HankoMail is a desktop app: nothing is deployed, and a promotion is a review tag
# (review/calendar-<n>) on calendar/main. Items about staging are n/a for that reason.
set -u
SHA="${1:?candidate sha required}"; shift || true
DOC_TRUTH="UNKNOWN"; [ "${1:-}" = "--doc-truth" ] && DOC_TRUTH="${2:-UNKNOWN}"
SLUG="calendar"
# CI's three jobs, on the worktree's own UI port (scripts/calendar-init.sh).
FULL_VERIFY='eval "$(scripts/calendar-init.sh | grep "^export ")" && scripts/check.sh && pnpm build && cargo test --manifest-path src-tauri/Cargo.toml'
NO_STAGING="desktop app; promotion is a review tag"
# Test files by path. The engine's #[cfg(test)] modules live inside src-tauri/src and are checked
# by the test-integrity reviewer at each step, not here.
TEST_PATHS="tests src-tauri/tests :(glob)src/**/*.test.ts :(glob)src/**/*.test.tsx"
MIGRATIONS_DIR="src-tauri/migrations"
LEDGER="DEPLOY_DELTAS.md"
MAX_MANUAL=2
fail=0; n=0
item(){ n=$((n+1)); if [ "$1" = PASS ]; then printf '%d. PASS — %s\n' "$n" "$2"; elif [ "$1" = NA ]; then printf '%d. n/a — %s\n' "$n" "$2"; else printf '%d. FAIL — %s\n' "$n" "$2"; fail=1; fi; }

# 0. placeholders left?
if grep -v '^[[:space:]]*#' "$0" | grep -q '"<[a-z][a-z ]*>"'; then echo "0. FAIL — placeholders left in $(basename "$0"); an empty gate is worse than no gate"; exit 1; fi

LAST_TAG="$(git tag -l "review/${SLUG}-*" --sort=-v:refname | head -1)"
RANGE="${LAST_TAG:+${LAST_TAG}..}${SHA}"
git merge-base --is-ancestor "$SHA" "${SLUG}/main" 2>/dev/null || { echo "candidate $SHA is not on ${SLUG}/main"; exit 1; }

# 1. full verify at SHA (in a temporary worktree so the driver checkout stays put)
WT="$(mktemp -d)"; git worktree add -q --detach "$WT" "$SHA" && ( cd "$WT" && eval "$FULL_VERIFY" >/tmp/pc_full.log 2>&1 ) && item PASS "full verify green at $SHA" || item FAIL "full verify red — $(tail -1 /tmp/pc_full.log 2>/dev/null)"
git worktree remove -f "$WT" 2>/dev/null || true

# 2. env validator against staging — there is no staging
item NA "env validator: $NO_STAGING"

# 3–4. tripwires at SHA: hosts and engine limits
TW_WT="$(mktemp -d)"
if git worktree add -q --detach "$TW_WT" "$SHA"; then
  ( cd "$TW_WT" && scripts/check-hosts.sh >/tmp/pc_hosts.log 2>&1 ) && item PASS "check-hosts: every host literal is allowed" || item FAIL "check-hosts — $(head -1 /tmp/pc_hosts.log)"
  ( cd "$TW_WT" && node scripts/check-engine.mjs >/tmp/pc_engine.log 2>&1 ) && item PASS "check-engine: no violation over the baseline" || item FAIL "check-engine — $(head -1 /tmp/pc_engine.log)"
else
  item FAIL "check-hosts: could not check out $SHA"; item FAIL "check-engine: could not check out $SHA"
fi
git worktree remove -f "$TW_WT" 2>/dev/null || true

# 5. no existing test modified/deleted since the last review tag (added is fine)
MOD="$(git diff --name-status "$RANGE" -- $TEST_PATHS 2>/dev/null | grep -Ev '^A' || true)"
[ -z "$MOD" ] && item PASS "no existing test modified since ${LAST_TAG:-the start}" || item FAIL "modified/deleted tests: $(echo "$MOD" | awk '{print $2}' | tr '\n' ' ')"

# 6. migrations are append-only (R-migrations): no existing migration modified or deleted
MIG="$(git diff --name-status "$RANGE" -- "$MIGRATIONS_DIR" 2>/dev/null | grep -Ev '^A' || true)"
[ -z "$MIG" ] && item PASS "no released migration edited" || item FAIL "edited migrations: $(echo "$MIG" | awk '{print $2}' | tr '\n' ' ')"

# 7. every delta in window applied on staging — there is no staging
item NA "deltas applied on staging: $NO_STAGING"

# 8. every earlier review tag is an ancestor of the candidate
BAD=""; for t in $(git tag -l "review/${SLUG}-*"); do git merge-base --is-ancestor "$t" "$SHA" || BAD="$BAD $t"; done
[ -z "$BAD" ] && item PASS "all review tags are ancestors" || item FAIL "not ancestors (a fork?):$BAD"

# 9. doc-truth result handed in
[ "$DOC_TRUTH" = PASS ] && item PASS "doc-truth PASS" || item FAIL "doc-truth $DOC_TRUTH (run doc-truth-checker and pass --doc-truth PASS)"

# 10. manual deltas in window ≤ MAX_MANUAL
MANUAL="$(grep -cE '^\| S[0-9]+.*\| *manual' "$LEDGER" 2>/dev/null || true)"
[ "${MANUAL:-0}" -le "$MAX_MANUAL" ] && item PASS "manual deltas ${MANUAL:-0} ≤ $MAX_MANUAL" || item FAIL "manual deltas $MANUAL > $MAX_MANUAL"

# 11. the ledger agrees with git
scripts/progress-lint.sh "$SLUG" >/tmp/pc_lint.log 2>&1 && item PASS "progress-lint: $(tail -1 /tmp/pc_lint.log)" || item FAIL "progress-lint — $(tail -1 /tmp/pc_lint.log)"

[ $fail -eq 0 ] && echo "PROMOTE-CHECK $SHA → PROMOTABLE" || { echo "PROMOTE-CHECK $SHA → NOT PROMOTABLE"; exit 1; }
