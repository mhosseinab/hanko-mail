---
name: promote
description: Prepare and run a review checkpoint of calendar/main — one-page brief, doc-truth check, promote-check gate — then, only on my explicit go, tag review/calendar-<n> and push calendar/main and the tag. HankoMail is a desktop app, so nothing is deployed and nothing merges into main. Use for "promote", "promote up to S12", "what's promotable?".
argument-hint: [sha | S<N> | "check"]
disable-model-invocation: true
allowed-tools: Bash(git *) Bash(scripts/promote-check.sh *) Bash(scripts/progress-lint.sh *) Read Grep Glob Edit
---

Checkpoint window: from the last `review/calendar-*` tag to `$ARGUMENTS` (default: `calendar/main` HEAD).
You never merge into main, never release, never edit `CHANGELOG.md`, never release the window cap
by changing its numbers, and never tag or push without my "go". Run only when no execution segment
or orchestrator is running — you write the progress files, and only one writer may touch them at a
time. Before step 1: `git status` must be clean, `scripts/progress-lint.sh calendar` must report
`0 error(s)` (a ledger that disagrees with git cannot be promoted from), and the log's last entry
must not be an unfinished `MERGING` or dispatch; otherwise stop and ask me whether a run is still
in flight.

1. **Prepare, in parallel (fresh subagents):**
   - `promotion-brief-writer` → `docs/briefs/review-calendar-<n>.md` (one page; flag rate stated;
     "Not verified" section).
   - `doc-truth-checker` on `docs/ARCHITECTURE.md` → PASS/FAIL with 5 confirmed/refuted claims.
   - `promote-checker` → runs `scripts/promote-check.sh <sha>`; PASS/FAIL/n/a per item (hand it the
     doc-truth result for the doc-truth item).
2. **Reconcile.** Any FAIL, any refuted doc claim, or flag rate > 20% → report **NOT PROMOTABLE**
   with the exact blockers and stop. Else report **PROMOTABLE**: brief path, the flagged steps to
   deep-read (offer `/explain S<N>` for each), the deploy deltas in `DEPLOY_DELTAS.md` that I must
   apply by hand (scripted/manual lines verbatim), and wait.
3. **On my "go":** `git tag review/calendar-<n> <sha>`; push `calendar/main` and the tag from the
   driver checkout, which is on `calendar/main` (my approval covers both; never main, never
   force); append the Promotions row in `docs/calendar-progress.md`, a
   `checkpoint review/calendar-<n>` line under *Later* in each included step record, and a log
   entry; reset the window's "Steps since" count; commit them as
   `progress: review/calendar-<n>`; report and stop. When I say a manual delta is applied, mark its
   row in `DEPLOY_DELTAS.md` `applied(<date>)`.
4. If `$ARGUMENTS` is `check`: run only step 1's `promote-checker` and report.
