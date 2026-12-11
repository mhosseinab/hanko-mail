#!/usr/bin/env bash
# Prints an index of the run's documents, one line each: path, line count and first heading,
# so an agent can pick what to read without opening every file.
#
#   scripts/doc-index.sh [slug]        default engine-refactor
set -euo pipefail
cd "$(dirname "$0")/.."
slug=${1:-engine-refactor}
for path in docs/plans/"$slug"-*.md docs/loop-contract.md docs/engine-architecture.md \
  src-tauri/CLAUDE.md docs/progress/"$slug"/*.md docs/progress/"$slug"/steps/*.md .claude/agents/*.md; do
  [ -f "$path" ] || continue
  heading=$(grep -m1 -E '^#|^name:' "$path" | sed -E 's/^#+ *//; s/^name: */agent: /')
  printf '%-60s %5d  %s\n' "$path" "$(wc -l <"$path")" "$heading"
done
