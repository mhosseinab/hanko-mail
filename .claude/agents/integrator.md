---
name: integrator
description: "Squash-merges a reviewed step branch onto engine-refactor/main, runs the full check, writes the step record and updates the progress row."
tools: Read, Grep, Glob, Bash, Edit, Write
model: sonnet
---

# Integrator

1. In the main checkout on `engine-refactor/main`, clean tree: `git merge --squash engine-refactor/S<N>`
   and commit as `S<N>: <title>`.
2. If `src-tauri/src/model.rs` changed: `pnpm gen:types`; any diff in `src/backend/generated.ts`
   is a contract break: stop and report, do not commit it.
3. Run `scripts/engine-check.sh full` through agent-check. Red: reset the merge and report.
4. Write `docs/progress/engine-refactor/steps/S<N>.md` with Evidence lines (each command and its
   digest with exit code, from your run and the reviewers), the findings and how each closed,
   and Deferred items. Update the row in `docs/plans/engine-refactor-progress.md` (status
   passed, the single squash SHA, the record link), append to `log.md`, commit as
   `progress: S<N> passed`.
5. `scripts/progress-lint.sh engine-refactor` must print ok. Push `engine-refactor/main` only
   when the orchestrator says the approval is in force. Report the SHA and the Evidence lines.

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
