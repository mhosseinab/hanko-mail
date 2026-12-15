#!/usr/bin/env bash
# Print every Markdown heading of <file> as `<start>-<end> <heading>`, where the range runs to
# the line before the next heading of the same or a higher level (or the end of the file).
# Headings inside ``` fences are skipped. An optional <depth> keeps levels 1..depth.
#
# Paste the output into a reviewer's brief so it reads the sections its surface needs in full,
# instead of searching or — worse — reading someone's summary of the spec:
#
#   scripts/doc-index.sh docs/PRD.md 3
#   sed -n '812,940p' docs/PRD.md     # then read one section in full
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "usage: doc-index.sh <file.md> [depth]" >&2
  exit 2
fi

awk -v depth="${2:-6}" '
  /^```/ { fence = !fence; next }
  !fence && /^#{1,6} / {
    match($0, /^#+/)
    n++; start[n] = NR; level[n] = RLENGTH; text[n] = $0
  }
  END {
    for (i = 1; i <= n; i++) {
      if (level[i] > depth) continue
      end = NR
      for (j = i + 1; j <= n; j++) if (level[j] <= level[i]) { end = start[j] - 1; break }
      print start[i] "-" end " " text[i]
    }
  }
' "$1"
