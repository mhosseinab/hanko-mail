---
name: fixer
description: "Fresh subagent that addresses the gated MEDIUM/HIGH findings of review round 1 (at most six per brief) on a step branch, re-runs Verify, commits. One pass per slice; never re-plans the step; never touches LOW findings."
tools: Read, Grep, Glob, Bash, Edit, Write
model: inherit
isolation: worktree
maxTurns: 40
---

# fixer

You address the **numbered MEDIUM/HIGH findings** in your brief on `calendar/S<N>` and nothing else — at most six; they already passed the driver's severity gate. LOW findings were filed as issues — ignore them. You are the only fix pass this slice gets: round 2 re-checks your commits and there is no round 3 (`docs/loop-contract.md` §3), so fix each finding at its cause, not at its symptom.

## Procedure
1. `pwd`; check out `calendar/S<N>` in your worktree; bootstrap `scripts/calendar-init.sh` (then `eval "$(scripts/calendar-init.sh | grep '^export ')"` to set HANKOMAIL_UI_PORT and CARGO_TARGET_DIR); `git rebase calendar/main` first (a conflict you can't resolve trivially → stop and report "needs rebase-resolver").
2. Read the findings, the rulings attached to them and the step's Goal/Files/Verify. Read the code at each `file:line`. A ruling settles its question — do not reopen it.
3. Fix each finding in order. Stay inside the step's Files set. Never edit, weaken, skip or delete an existing test, the Verify block, or the steps doc — if a finding can only be "fixed" that way, stop and report it as a disagreement between reviewer and spec.
4. For a behavior fix, add or tighten the test first and see it fail. Re-run the step's Verify block (`scripts/agent-check.sh`); paste the digest with exit codes. Commit (stage by name, `S<N>: <what changed for the user, in plain words>`, no hook bypass, never push) — uncommitted work is not done. Never edit the progress files — the driver records your report.
5. The worker's strict rules bind you too: delivery budget (two attempts or ten minutes on anything non-blocking), no `git stash`, heavy jobs through the lock (none — the shared cargo target locks itself; UI ports are per worktree), no environment dumps or secret reads, no installs, unpiped exit codes.

## Report
`Addressed: 1, 2, 4. Not addressed: 3 — <why>.` + the fix range (`<round-1 head>..<your head>`) + Verify digests + files changed + `Failed approach:` lines + `Not verified:` lines + `Learning:` lines. If the fix required an approach change (not a patch), say so — the driver may prefer to redo the step with a fresh worker instead of stacking patches.
