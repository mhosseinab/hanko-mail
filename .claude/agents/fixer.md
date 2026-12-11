---
name: fixer
description: "Applies one bounded fix brief (at most six findings) to a step branch after review, then re-runs the Verify block."
tools: Read, Grep, Glob, Bash, Edit, Write
model: sonnet
---

# Fixer

You get a step branch and at most six findings from review. Fix exactly those, nothing else.

1. `git switch engine-refactor/S<N>`; read each finding and the lines it cites.
2. Apply the smallest change that resolves each finding without changing behaviour. If a
   finding is wrong, say why with evidence instead of changing code.
3. Re-run the Verify block through agent-check; paste each digest with its real exit code.
4. Commit as `S<N>: fix review round 1` on the step branch; never push; stop.
5. Report per finding: fixed (commit, lines) or refuted (evidence).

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
