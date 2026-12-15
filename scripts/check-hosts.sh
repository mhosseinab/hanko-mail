#!/bin/sh
# The hosts tripwire: every https://<host> literal in the engine's code (src-tauri/src, outside
# #[cfg(test)] items and comments) must be in scripts/allowed-hosts.txt, which names the PRIVACY.md
# row each host belongs to. A new connection needs the user's agreement and a PRIVACY.md entry
# first (AGENTS.md, Security and privacy); then add its host here.
#   scripts/check-hosts.sh          exit 1 and one line per unlisted host
#   scripts/check-hosts.sh --list   print every host found, with the files that name it
# POSIX sh: dash has no pipefail, and no pipeline here needs it.
set -u
(set -o pipefail) 2>/dev/null && set -o pipefail
cd "$(dirname "$0")/.."
allowed=scripts/allowed-hosts.txt

# host<TAB>file for every literal. check-engine.mjs --production drops comments and #[cfg(test)]
# items, finding them with strings and characters blanked, so a brace in a literal cannot end or
# extend a test item. Scheme and host are compared in lower case, a user name before `@` and a
# port are dropped, and any other authority (an IP literal like [::1], or `\` where the address
# goes on in the next line) is reported as it stands. A `{...}` placeholder is a host that comes
# from elsewhere (the user's own server) and is not checked; a bare "https://" names no host.
production=$(find src-tauri/src -name '*.rs' -exec node scripts/check-engine.mjs --production {} +) \
  || { echo "check-hosts: scripts/check-engine.mjs --production failed"; exit 1; }
found=$(printf '%s\n' "$production" | awk -F'\t' '
    {
      file = $1; line = tolower(substr($0, length($1) + 2))
      while (match(line, /https:\/\/[^\/?#" \t]*/)) {
        host = substr(line, RSTART + 8, RLENGTH - 8)
        line = substr(line, RSTART + RLENGTH)
        if (host == "" && line == "") host = "<end of line>"
        sub(/^.*@/, "", host)
        sub(/:([0-9]*|\{[^}]*\})$/, "", host)
        if (host != "" && host !~ /^\{/) print host "\t" file
      }
    }' | sort -u)

if [ "${1:-}" = "--list" ]; then
  printf '%s\n' "$found" | awk -F'\t' 'NF { files[$1] = files[$1] " " $2 } END { for (h in files) print h ":" files[h] }' | sort
  exit 0
fi

known=$(sed 's/#.*//' "$allowed" | tr -d '[:blank:]' | grep -v '^$')
tab=$(printf '\t')
bad=0
while IFS="$tab" read -r host file; do
  [ -n "$host" ] || continue
  if ! printf '%s\n' "$known" | grep -qxF "$host"; then
    echo "$file: https://$host is not in $allowed (list it in PRIVACY.md first)"
    bad=1
  fi
done <<EOF
$found
EOF
if [ "$bad" -ne 0 ]; then echo "check-hosts: unlisted host(s)"; exit 1; fi
echo "check-hosts: ok ($(printf '%s\n' "$known" | wc -l | tr -d ' ') allowed host(s))"
