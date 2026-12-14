#!/usr/bin/env bash
# PreToolUse(Bash) guard for the engine refactor loop and the calendar run. Refuses, with exit 2
# and a reason on stderr, commands that lose or overwrite shared work: git stash (the stack is
# shared by every worktree), git reset --hard, git clean -f, git checkout -- ., git restore
# --source, force pushes, any push to the redesign's branch or to main, and a push to
# calendar/main from a checkout that is not on calendar/main.
input=$(cat)
refuse() { echo "guard-bash: refused: $1" >&2; exit 2; }
# Fail closed: without jq, or with input that does not parse, nothing can be checked.
command -v jq >/dev/null 2>&1 || refuse "jq is missing, so the command cannot be checked"
command=$(printf '%s' "$input" | jq -er '.tool_input.command // ""' 2>/dev/null) \
  || refuse "the hook input did not parse, so the command cannot be checked"
[ -n "$command" ] || exit 0
if printf '%s' "$command" | grep -Eq '(^|[^[:alnum:]_-])git([[:space:]]+-[^[:space:]]+([[:space:]]+[^-[:space:]][^[:space:]]*)?)*[[:space:]]+stash([[:space:]]|$)' \
  && ! printf '%s' "$command" | grep -Eq 'stash[[:space:]]+list([[:space:]]|$)'; then
  refuse "git stash is shared by every worktree; commit work in progress instead"
fi
# The same git-with-options prefix as above, for the commands that discard uncommitted work.
git_cmd='(^|[^[:alnum:]_-])git([[:space:]]+-[^[:space:]]+([[:space:]]+[^-[:space:]][^[:space:]]*)?)*[[:space:]]+'
if printf '%s' "$command" | grep -Eq "${git_cmd}reset([[:space:]]+[^;&|]*)?[[:space:]]--hard([[:space:]]|$)"; then
  refuse "git reset --hard discards work and can move a branch others build on; commit, or ask the human"
fi
if printf '%s' "$command" | grep -Eq "${git_cmd}clean([[:space:]]+[^;&|]*)?[[:space:]](-[[:alnum:]]*f[[:alnum:]]*|--force)([[:space:]]|$)"; then
  refuse "git clean -f deletes untracked files, which may be another session's work"
fi
if printf '%s' "$command" | grep -Eq "${git_cmd}checkout[[:space:]]+--[[:space:]]+\.([[:space:]]|$|[;&|])"; then
  refuse "git checkout -- . discards every uncommitted change in the tree; stage and commit by name"
fi
if printf '%s' "$command" | grep -Eq "${git_cmd}restore([[:space:]]+[^;&|]*)?[[:space:]](--source|-s)([=[:space:]]|$)"; then
  refuse "git restore --source puts another commit's files in the tree; the next commit would revert merged work"
fi
if printf '%s' "$command" | grep -Eq 'git([[:space:]]+[^;&|]*)?[[:space:]]push([[:space:]]|$)'; then
  # Quotes are dropped so that "main" or 'ui-refactor' match like main or ui-refactor.
  push=$(printf '%s' "$command" | grep -Eo 'push[^;&|]*' | tr -d "\"'")
  if printf '%s' "$push" | grep -Eq '(^|[[:space:]])(-[[:alnum:]]*f[[:alnum:]]*|--force|--force-with-lease[^[:space:]]*|--mirror|--delete|-d)([[:space:]]|$)|[[:space:]]\+[^[:space:]]+'; then
    refuse "force pushes and remote deletes are not allowed"
  fi
  # The owner allowed pushes to ui-refactor on 2026-12-11 (the S22 merge); main stays theirs.
  if printf '%s' "$push" | grep -Eq '(^|[[:space:]]|:|refs/heads/)(ui-refactor/main|main|master)([[:space:]]|$)'; then
    refuse "pushing to main is the human's step (S22)"
  fi
  # calendar/main is pushed only from the driver's checkout, which is on calendar/main.
  if printf '%s' "$push" | grep -Eq '(^|[[:space:]]|:|refs/heads/)calendar/main([[:space:]]|$)' \
    && [ "$(git branch --show-current 2>/dev/null)" != "calendar/main" ]; then
    refuse "calendar/main is pushed only from a checkout on calendar/main (the driver's)"
  fi
fi
exit 0
