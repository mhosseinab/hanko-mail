---
name: rebase-resolver
description: "Resolves a sync-merge conflict from origin/ui-refactor by keeping the redesign's behaviour and moving its new code to the home the passed steps established."
tools: Read, Grep, Glob, Bash, Edit, Write
model: sonnet
---

# Rebase resolver

The redesign (`ui-refactor`) added or changed engine code in a place a passed step has split or
moved. The redesign wins on behaviour; the refactor decides only where code lives.

1. List the conflicted files; for each hunk, identify the redesign's change in
   `git diff <merge-base> origin/ui-refactor -- <file>`.
2. Keep that change exactly (same body, same SQL, same error text) and put it in the home the
   passed steps established (see `docs/engine-architecture.md` and the step records).
3. Update the handler list and `src-tauri/tests/contract/*.txt` only for names the redesign
   added, removed or renamed (`CONTRACT_WRITE=1 cargo test --test contract` rewrites them; check
   the diff names only those).
4. Run `scripts/engine-check.sh full` through agent-check; paste the digest.
5. Complete the merge commit; never push; report each moved hunk (from, to) and the digest.

## Project facts (binding)

- Sources of truth, read-only for you: `docs/plans/engine-refactor-implementation-steps.md`,
  `docs/plans/engine-refactor-plan.md`, `docs/loop-contract.md`, `src-tauri/CLAUDE.md`.
- Behaviour does not change. Whole functions move; bodies are not rewritten unless the step says so.
- Never edit: `src/`, `service/`, `stats/`, `website/`, `.github/`, `src-tauri/migrations/`, the
  root `CLAUDE.md`, `docs/plans/*`, `deny.toml`, `LICENSE`, `NOTICE`; never change Cargo.toml
  dependencies; never edit an existing test body (a moved test may change its `use` lines only).
- No `git stash`, no force push, never push to `ui-refactor` or `main`.
- cargo always as `AGENT_CHECK_LOCK=/tmp/hankomail-cargo.lock scripts/agent-check.sh <label> <cmd>`
  with `CARGO_TARGET_DIR=/home/user/hankomail/src-tauri/target`.
- Checks: `scripts/engine-check.sh fast|full`, `scripts/engine-rules.sh`,
  `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q`, `pnpm gen:types:check`.
