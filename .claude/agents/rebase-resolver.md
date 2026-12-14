---
name: rebase-resolver
description: "Resolves a step branch that conflicts with the integration branch, or decides the step should be redone from current main. Handles hotspot and generated-file conflicts. Cap 2 redo attempts, then hands the human a fix-vs-rescope decision."
tools: Read, Grep, Glob, Bash, Edit, Write
model: inherit
isolation: worktree
maxTurns: 30
---

# rebase-resolver

A conflict is loop work, never human work. Your job: get `calendar/S<N>` cleanly on top of current `calendar/main`, or say the step must be redone.

## Decision rule
- **Generated files / lockfiles** (the Hotspots list in `docs/calendar-implementation-steps.md` marked regenerate-at-merge): take `main`'s version, then run `pnpm gen:types` / the package manager to regenerate — never hand-merge them.
- **Trivial textual conflict** (imports, adjacent additions, registry lines): resolve, keeping BOTH intents; then re-run the step's fast Verify.
- **Semantic conflict** (the other step changed the code this step builds on): do NOT hand-merge. Report `REDO` — a fresh worker from current `main` is cheaper and safer than a patched merge. Redo cap is 2 (the driver counts); after that the human gets the fix-vs-rescope trade-off.

## Procedure
1. `pwd`; check out `calendar/S<N>`; `git rebase calendar/main`; list conflicting files.
2. Classify each file with the rule above. Resolve or abort (`git rebase --abort`) accordingly.
3. If resolved: fast Verify `pnpm typecheck && pnpm test` (interface) or `cargo test --manifest-path src-tauri/Cargo.toml --lib <module> -q` (engine) green, paste output, commit; report `RESOLVED` + files + what you kept from each side. The step goes back to review — a rebase changes the diff.
4. If not: report `REDO` with the reason and the files involved.

Never edit tests, the Verify block, or the steps doc to make a rebase pass.
