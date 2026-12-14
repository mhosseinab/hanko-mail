#!/usr/bin/env bash
# The hosts tripwire: every https://<host> literal in the engine's code (src-tauri/src, outside
# #[cfg(test)] items and comments) must be in scripts/allowed-hosts.txt, which names the PRIVACY.md
# row each host belongs to. A new connection needs the user's agreement and a PRIVACY.md entry
# first (AGENTS.md, Security and privacy); then add its host here.
#   scripts/check-hosts.sh          exit 1 and one line per unlisted host
#   scripts/check-hosts.sh --list   print every host found, with the files that name it
set -uo pipefail
cd "$(dirname "$0")/.."
allowed=scripts/allowed-hosts.txt

# host<TAB>file for every literal. check-engine.mjs --production drops comments and #[cfg(test)]
# items, finding them with strings and characters blanked, so a brace in a literal cannot end or
# extend a test item.
files=$(find src-tauri/src -name '*.rs' | sort)
production=$(node scripts/check-engine.mjs --production $files) \
  || { echo "check-hosts: scripts/check-engine.mjs --production failed"; exit 1; }
found=$(printf '%s\n' "$production" | awk -F'\t' '
    {
      file = $1; line = substr($0, length($1) + 2)
      while (match(line, /https:\/\/[A-Za-z0-9.-]+/)) {
        print substr(line, RSTART + 8, RLENGTH - 8) "\t" file
        line = substr(line, RSTART + RLENGTH)
      }
    }' | sort -u)

if [ "${1:-}" = "--list" ]; then
  printf '%s\n' "$found" | awk -F'\t' 'NF { files[$1] = files[$1] " " $2 } END { for (h in files) print h ":" files[h] }' | sort
  exit 0
fi

known=$(sed 's/#.*//' "$allowed" | tr -d '[:blank:]' | grep -v '^$')
bad=0
while IFS=$'\t' read -r host file; do
  [ -n "$host" ] || continue
  if ! printf '%s\n' "$known" | grep -qxF "$host"; then
    echo "$file: https://$host is not in $allowed (list it in PRIVACY.md first)"
    bad=1
  fi
done <<<"$found"
if [ "$bad" -ne 0 ]; then echo "check-hosts: unlisted host(s)"; exit 1; fi
echo "check-hosts: ok ($(printf '%s\n' "$known" | wc -l | tr -d ' ') allowed host(s))"
