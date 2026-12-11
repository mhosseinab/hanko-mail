#!/usr/bin/env bash
# Checks a run's progress table (docs/plans/<slug>-progress.md) against its records:
# every status is one of pending | in_progress | passed | blocked (a note in brackets after
# pending is allowed); every passed row has exactly one commit SHA that exists, and a record
# file that exists. Prints one line per problem and exits 1 if there is any.
#
#   scripts/progress-lint.sh engine-refactor
set -uo pipefail
cd "$(dirname "$0")/.."
slug=${1:?usage: scripts/progress-lint.sh <slug>}
file=docs/plans/$slug-progress.md
records=docs/progress/$slug/steps
[ -f "$file" ] || { echo "progress-lint: $file not found"; exit 1; }
problems=0
report() { echo "progress-lint: $*"; problems=$((problems + 1)); }

# Rows of the status table: | Step | Title | Status | Att. | SHA | Record | Note |
while IFS='|' read -r _ step _ status _ sha record _; do
  step=$(echo "$step" | xargs); status=$(echo "$status" | xargs)
  sha=$(echo "$sha" | xargs); record=$(echo "$record" | xargs)
  case "$status" in
    pending* | in_progress | blocked) ;;
    passed)
      if ! [[ "$sha" =~ ^\`?[0-9a-f]{7,40}\`?$ ]]; then
        report "$step is passed but its SHA is not one commit: '$sha'"
      elif ! git cat-file -e "${sha//\`/}^{commit}" 2>/dev/null; then
        report "$step is passed but commit $sha does not exist"
      fi
      # The record cell is a path or a Markdown link to one; default to steps/<step>.md.
      path=$(echo "$record" | sed -E 's/.*\(([^)]*)\).*/\1/; s/`//g')
      [ -z "$path" ] || [ "$path" = "—" ] && path=$records/$step.md
      [ -f "$path" ] || [ -f "docs/plans/$path" ] || [ -f "$records/$(basename "$path")" ] \
        || report "$step is passed but its record $path does not exist"
      ;;
    *) report "$step has an unknown status '$status'" ;;
  esac
done < <(grep -E '^\| *S[0-9]+ *\|' "$file")

if [ "$problems" -eq 0 ]; then
  echo "progress-lint: ok ($(grep -cE '^\| *S[0-9]+ *\|' "$file") rows)"
fi
[ "$problems" -eq 0 ]
