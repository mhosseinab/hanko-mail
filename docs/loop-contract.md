# The review–fix loop contract (single source)

Every driver, `run-step`, `review-step`, the reviewer and fixer agents and the progress template
point here. S0 copies this file verbatim into the target repo as `docs/loop-contract.md`, so agents
that can read only their worktree and their brief can read it too. **Do not restate these rules elsewhere** — a second copy drifts, and a drifted copy is
how a loop reopens. `docs/calendar-orchestrator-prompt.md` describes the roles and the state; this file decides when a
finding stops a step, how many rounds a step gets, and what happens when the rounds run out.

It exists because of two failures seen in real runs (lessons from earlier orchestrated runs, not kept in this repo): steps that looped
review → fix → review on findings nobody would have blocked a human PR for, and runs that drifted
from the plan into side work. A round budget that was only a number did not stop either; the
rules below are what the project that hit them adopted.

---

## 1. Severity gate (pasted verbatim into every reviewer brief; binding over a looser agent file)

- **HIGH** — wrong behavior the step owns, data loss, a security hole, a weakened / skipped /
  deleted test or check, a red Verify item, the Goal not met.
- **MEDIUM** — a *concrete* wrong behavior of a stated requirement (spec, plan §4 decision, ADR,
  design reference) **inside this step's scope**, or a test the step's Verify or the rules doc
  requires and that is missing — stated with `file:line` **and the failing scenario**.
- **LOW** — everything else, whatever the reviewer called it: "could break later", style, naming,
  refactor ideas, tests beyond what the step requires, an edge case with no realistic trigger,
  **a defect that existed before this diff**, anything that only touches code outside the diff.

The driver re-labels a MEDIUM that fails this test as LOW and writes the one-line reason in the
step's Open-work entry. **A HIGH is never downgraded by the driver**; a disputed HIGH goes to the
adviser (§5). A weakened test is HIGH by contract.

## 2. What each severity costs

- **HIGH / MEDIUM in round 1 → one fix pass.**
- **LOW never costs a round and never holds a merge.** File it (`gh issue create … --label
  "<slug>,low"`, or the step record's *Deferred* section without `gh`) and move on. A finding
  outside the step's scope becomes an issue, never a fix inside the step.

## 3. Rounds (budget: 2 per slice — one full, one scoped)

1. **Round 1 is the only full-depth review.** If it returns **more than six** HIGH + MEDIUM
   findings for one slice, the slice was too big: split the fixes into briefs of at most six
   findings each, and record a ruling to cut later steps smaller.
2. **Round 2 is a re-check of the fix, never a fresh review.** Its brief carries only: the round-1
   HIGH/MEDIUM findings, the rulings and refutations made on them, the fix range
   `<round-1 head>..HEAD`, and the spec sections those findings cite. Each reviewer marks every
   prior finding `FIXED` or `NOT FIXED` with `file:line`. A *new* finding blocks only when the fix
   commits introduced it **and** it is HIGH; anything else is an issue. A finding refuted by a
   recorded ruling may not be raised again without new evidence.
3. **There is no round 3.** After round 2:
   - open **MEDIUM** → filed (`--label "<slug>,medium"`), listed under the record's *Deferred*,
     and the slice merges (verdict `PASS_WITH_ISSUES`);
   - open **HIGH** → the adviser rules (§5). Never a silent "one more round".
4. **A red Verify is not a finding to defer.** It blocks the merge in every round.

A repo may record a different number in *Gates and rules in force*; the shape does not change:
exactly one full-depth round, scoped re-checks after it, and an explicit end.

## 4. Slices

- A large step may be cut into **slices** (disjoint, each independently verifiable on the step
  branch) **before round 1**; record them in the step's Open-work entry. The budget is per slice.
- **Slices are fixed at dispatch.** Adding one after review has started needs a recorded ruling
  naming the findings it carries. A new slice is never a way to buy another round.
- A step that needs more than ~5 slices is several steps: stop, split it in the steps doc.

## 5. The adviser (open HIGH after round 2, disputed HIGH, complicated decisions)

A **read-only**, stronger-model agent (`adviser`): cannot edit, cannot spawn. The driver verifies
the model from the run's metadata and never substitutes silently — an unavailable adviser is
reported, not improvised. Its ruling is exactly one of:

- **(a) one bounded fix** for that finding only, checked by its Verify command or by the reporting
  reviewer alone — not a new full review;
- **(b) refuted or out of scope** → filed as an issue, merge;
- **(c) `blocked`** → the human gets a **fix-versus-rescope** choice with a recommendation (the
  script in `docs/calendar-orchestrator-prompt.md`). Write the STOP entry in Open work *before* stopping.

Record why advice was needed and what was decided. In an unattended run (c) marks the step
`blocked`, the run finishes independent steps and ends.

## 6. Rulings (the driver decides; it writes the decision down)

- Paperwork and non-critical ambiguity (labels, wording, ledger shape, a plan amendment that does
  not change scope) are decided by the driver as **recorded rulings**, without asking the human.
- **Product behavior the spec does not settle** is surfaced by the worker to the driver, never
  settled silently by a worker. The driver rules (adviser for complicated ones); mission-critical,
  irreversible or paid decisions go to the human.
- A ruling is one dated line: what, why, which finding or question it answers. Step-local rulings
  live in the step's Open-work entry and then its record; a ruling that binds more than one step
  goes to `docs/progress/<slug>/rulings.md` and, if it binds every later step, to *Gates and rules
  in force*.
- **Every reviewer brief carries the rulings that touch its diff.** A review run without them
  re-litigates settled decisions and burns the round.
- A corrected ruling names the one it replaces and lists the dropped approach under *Failed
  approaches*.

## 7. Plan anchor (what keeps the run on the plan)

- **Every dispatch names the plan step it serves or waits for.** Work that serves no step is not
  dispatched.
- Plan steps get worker slots first. Issue fixers take at most a third of the slots, and only when
  no plan step is free, or when the issue blocks a pending step or is a HIGH. A standing "no new
  LOW fixes" pause is a legitimate setting; LOWs keep being *filed*.
- Before dispatching any issue, check **already fixed vs still broken** against the current
  integration branch.
- **Merge promptly.** A slice that passes merges in the same driver turn, before new work is
  dispatched.
- Plan drift (three or more remaining steps no longer match the code) stops dispatch in that lane
  until the plan is amended as a ruling.

## 8. Delivery budget (anti-stall) — binds the driver and every dispatch

- Before investigating anything, name the acceptance criterion it blocks. None → record a
  follow-up and continue the deliverable.
- A **non-blocking** problem gets **two targeted attempts or ten minutes**, whichever comes first.
  Then stop, record the evidence and the smallest next action once, and move on. A new tool, agent
  or hypothesis does not reset the budget.
- A real blocker (correctness, security, data loss, a required Verify item) is isolated to its
  first failing check and reported with evidence. It is never bypassed, weakened or retried
  indefinitely.
- **Reuse evidence for unchanged code.** Repeat a check only after a material change or at a
  required integration gate. No full-suite rerun for a comment, formatting or a fresh timestamp;
  a second full run on the same database is not new evidence.
- Delegate a bounded deliverable end to end; do not approve each edit. No meaningful diff or test
  result within about ten minutes → cancel and re-split, do not stack prompts or agents.

## 9. Approval scope (ask once per delivery, not once per push)

An approval covers a **scoped delivery** and persists until it completes or the human revokes it:
"push, finish CI, merge when green" covers the follow-up commits, pushes and CI repairs strictly
needed for that outcome. Ask again only for new scope, a hard gate (destructive, paid/live,
production, human sign-off, third-party live data), a CI/CD or runner change, or anything the
human denied. A denial is never worked around. The driver owns remote writes; workers never push.

## 10. Acceptance that needs a human eye does not hold the lane

When every functional Verify item has passed and only visual/design comparison (or another
human-eye acceptance) remains, the row becomes **`visual_pending`**: the code merges, each
remaining item is filed as an issue for the step, and the lane may start its next step on files
that do not overlap. A merged `visual_pending` step satisfies Depends-on; its files stay reserved
for those issues; it becomes `passed` only when they close. Thresholds and references do not move.
