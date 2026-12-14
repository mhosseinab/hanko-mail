#!/usr/bin/env bash
# progress-lint — does the ledger agree with git? A row is a claim until git agrees with it.
#
#   scripts/progress-lint.sh <slug> [docs-dir]        (docs-dir defaults to docs)
#
# Run by the driver at every session start/resume and before a promotion. Read-only.
# Prints one line per finding: `ERROR <where> — <what>` or `WARN <where> — <what>`.
# Exit 1 when there is at least one ERROR, else 0.
#
# Checks
#   E1  passed row without a step record file
#   E2  passed / visual_pending row whose SHA cell is not exactly one commit (a range, empty, …)
#   E3  that commit does not exist or is not reachable from <slug>/main
#   E4  that commit's subject does not start with "S<N>:" (the squash convention)
#   E5  a relative link in the main file points at a file that does not exist
#   E6  a squash commit "S<N>:" is on <slug>/main but the row is not passed / visual_pending
#   E7  index or tree of this checkout is not clean (staged or modified tracked files)
#   E8  a status value outside pending|in_progress|passed|blocked|visual_pending
#   W1  in_progress row without a branch <slug>/S<N>
#   W2  blocked or in_progress row with no entry under "## Open work"
#   W3  pending row still noted STUB although the steps doc has a Verify for that step
#   W4  a record file under steps/ whose row is not passed
#   W5  main file longer than (rows + 160) lines, or more than 15 Learnings
#   W6  a step record longer than 300 lines without a history file beside it
set -u

SLUG="${1:?usage: progress-lint.sh <slug> [docs-dir]}"
DOCS="${2:-docs}"
MAIN="$DOCS/$SLUG-progress.md"
STEPS_DOC="$DOCS/$SLUG-implementation-steps.md"
REC_DIR="$DOCS/progress/$SLUG/steps"
BRANCH="$SLUG/main"
errors=0; warns=0
err()  { printf 'ERROR %s — %s\n' "$1" "$2"; errors=$((errors+1)); }
warn() { printf 'WARN  %s — %s\n' "$1" "$2"; warns=$((warns+1)); }

[ -f "$MAIN" ] || { echo "ERROR $MAIN — main progress file not found"; exit 1; }
git rev-parse --git-dir >/dev/null 2>&1 || { echo "ERROR . — not a git repository"; exit 1; }
git rev-parse --verify -q "$BRANCH" >/dev/null || { echo "ERROR $BRANCH — integration branch not found"; exit 1; }

# --- E7: clean index and tree ---------------------------------------------------------------
staged="$(git diff --cached --name-only | head -5 | tr '\n' ' ')"
[ -z "$staged" ] || err "index" "staged paths present ($staged…) — an index that is not HEAD is how a commit reverts merged steps"
dirty="$(git status --porcelain --untracked-files=no | head -5 | awk '{print $2}' | tr '\n' ' ')"
[ -z "$dirty" ] || err "worktree" "modified tracked files ($dirty…) — a crashed state write? see harness-loop.md §6"

# --- rows -------------------------------------------------------------------------------------
# A status row is a table line whose first cell is a step id (S0, S12, S4B, S-hotfix, R6, Q1a …)
# and that has a status cell. Columns are located from the table's header line, so an extra
# leading "Lane" column or reordered columns are fine.
rows="$(awk -F'|' '
  function trim(x){ gsub(/^[ \t]+|[ \t]+$/,"",x); return x }
  /^\|/ {
    isHeader=0
    for (i=2;i<NF;i++){ c=tolower(trim($i)); if (c=="status") isHeader=1 }
    if (isHeader){
      delete col
      for (i=2;i<NF;i++){ c=tolower(trim($i))
        if (c=="step"||c=="id") col["id"]=i
        else if (c=="status") col["status"]=i
        else if (c=="sha"||c=="commit") col["sha"]=i
        else if (c=="record"||c=="log") col["record"]=i
        else if (c=="note") col["note"]=i }
      inTable=1; next
    }
    if (inTable && ("id" in col) && ("status" in col)){
      id=trim($(col["id"])); if (id ~ /^-+$/ || id=="") next
      if (id !~ /^[A-Z][A-Za-z0-9-]*$/) next
      printf "%s\t%s\t%s\t%s\t%s\n", id, trim($(col["status"])), (("sha" in col)?trim($(col["sha"])):""), (("record" in col)?trim($(col["record"])):""), (("note" in col)?trim($(col["note"])):"")
    }
    next
  }
  { inTable=0 }
' "$MAIN")"

nrows=0
passed_ids=" "
while IFS=$'\t' read -r id status sha record note; do
  [ -n "$id" ] || continue
  nrows=$((nrows+1))
  case "$status" in
    pending|in_progress|passed|blocked|visual_pending) ;;
    *) err "$id" "unknown status '$status'"; continue ;;
  esac
  if [ "$status" = passed ] || [ "$status" = visual_pending ]; then
    passed_ids="$passed_ids$id "
    one="$(printf '%s' "$sha" | tr -d '`' | tr -d '[:space:]')"
    if ! printf '%s' "$one" | grep -Eq '^[0-9a-f]{7,40}$'; then
      err "$id" "SHA cell is not one commit: '$sha' (a row cites the squash commit, never a range)"
    elif ! git cat-file -e "$one^{commit}" 2>/dev/null; then
      err "$id" "commit $one does not exist in this repository"
    elif ! git merge-base --is-ancestor "$one" "$BRANCH" 2>/dev/null; then
      err "$id" "commit $one is not reachable from $BRANCH — merged somewhere else, or not merged"
    else
      subj="$(git log -1 --format=%s "$one")"
      case "$subj" in "$id:"*) ;; *) err "$id" "commit $one is '$subj', expected '$id: …'";; esac
    fi
  fi
  if [ "$status" = passed ]; then
    [ -f "$REC_DIR/$id.md" ] || err "$id" "passed, but no record at $REC_DIR/$id.md — a passed row without evidence is not valid"
  fi
  if [ "$status" = in_progress ]; then
    git rev-parse --verify -q "$SLUG/$id" >/dev/null || warn "$id" "in_progress, but branch $SLUG/$id does not exist"
  fi
  if [ "$status" = in_progress ] || [ "$status" = blocked ]; then
    awk '/^## Open work/{f=1;next} /^## /{f=0} f' "$MAIN" | grep -q "\*\*$id\b" \
      || warn "$id" "$status, but no entry under '## Open work'"
  fi
  if [ "$status" = pending ] && printf '%s' "$note" | grep -q 'STUB' && [ -f "$STEPS_DOC" ]; then
    awk -v id="$id" '$0 ~ "^#+ "id"( |$)"{f=1;next} /^#+ [A-Z][A-Za-z0-9-]* /{f=0} f && /\*\*Verify/{found=1} END{exit !found}' "$STEPS_DOC" \
      && warn "$id" "noted STUB, but the steps doc has a Verify block for it — update the note"
  fi
done <<EOF_ROWS
$rows
EOF_ROWS

[ "$nrows" -gt 0 ] || err "$MAIN" "no status rows found (expected a table with Step|Id and Status columns)"

# --- E6: squash commits on the branch whose row is not passed --------------------------------
git log --format='%h %s' "$BRANCH" | grep -E '^[0-9a-f]+ [A-Z][A-Za-z0-9-]*: ' | while read -r h subj; do
  sid="${subj%%:*}"
  printf '%s\n' "$rows" | cut -f1 | grep -qx "$sid" || continue       # not a step id of this ledger
  git log --format=%s "$h..$BRANCH" | grep -q "^Revert \"$sid:" && continue   # reverted later
  case "$passed_ids" in *" $sid "*) ;; *) echo "ERROR $sid — squash commit $h is on $BRANCH but the row is not passed (merged without record — run the integrator's resume path)";; esac
done > /tmp/progress-lint.$$ 2>/dev/null
if [ -s /tmp/progress-lint.$$ ]; then cat /tmp/progress-lint.$$; errors=$((errors+$(wc -l < /tmp/progress-lint.$$))); fi
rm -f /tmp/progress-lint.$$

# --- E5: dangling relative links in the main file --------------------------------------------
base="$(dirname "$MAIN")"
grep -o '](\([^)#]*\)[^)]*)' "$MAIN" | sed 's/^](//; s/[#)].*$//' | sort -u | while read -r target; do
  [ -n "$target" ] || continue
  case "$target" in http://*|https://*|mailto:*|\<*) continue;; esac
  [ -e "$base/$target" ] || echo "ERROR link — $target does not exist (dangling citation)"
done > /tmp/progress-lint.$$ 2>/dev/null
if [ -s /tmp/progress-lint.$$ ]; then cat /tmp/progress-lint.$$; errors=$((errors+$(wc -l < /tmp/progress-lint.$$))); fi
rm -f /tmp/progress-lint.$$

# --- W4 / W6: records -------------------------------------------------------------------------
if [ -d "$REC_DIR" ]; then
  for f in "$REC_DIR"/*.md; do
    [ -e "$f" ] || continue
    name="$(basename "$f" .md)"
    case "$name" in *.reverted-*|*.history) continue;; esac
    case "$passed_ids" in *" $name "*) ;; *) warn "$name" "record $f exists but the row is not passed";; esac
    lines="$(wc -l < "$f")"
    [ "$lines" -le 300 ] || [ -f "$REC_DIR/$name.history.md" ] || warn "$name" "record is $lines lines — keep a current-state head, move history to $name.history.md"
  done
fi

# --- W5: main file size -----------------------------------------------------------------------
total="$(wc -l < "$MAIN")"
[ "$total" -le $((nrows + 160)) ] || warn "$MAIN" "$total lines for $nrows rows — closed work is not moving into step records"
learn="$(awk '/^## Learnings/{f=1;next} /^## /{f=0} f && /^- /{n++} END{print n+0}' "$MAIN")"
[ "$learn" -le 15 ] || warn "$MAIN" "$learn Learnings (cap 15) — promote the permanent ones to the rules doc"

printf 'progress-lint %s: %d rows, %d error(s), %d warning(s)\n' "$SLUG" "$nrows" "$errors" "$warns"
[ "$errors" -eq 0 ]
