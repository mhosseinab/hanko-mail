# Calendar — Orchestration Progress

**Durable state for the driver.** On start or resume, RUN THE SESSION-START RITUAL:
1. pwd
2. `scripts/calendar-init.sh` (before S0: `pnpm install --frozen-lockfile`)
3. `git log --oneline -15`
4. Read this file.
5. `tail -n 30 docs/progress/calendar/log.md`
6. `scripts/progress-lint.sh calendar`
7. Fast verify green.

Workers never edit this file; they report, and the driver writes.

- Source script: `calendar-implementation-steps.md` (S0..S19, read-only). Plan:
  `calendar-plan.md`. Driver: `calendar-orchestrator-prompt.md`.
- Integration branch: `calendar/main`, created at SETUP from `eb1490a` (the PR #4 branch, which
  contains origin/main 553fb0a). Initial commit: `9328870`.
- Step records: `docs/progress/calendar/steps/` · Log: `docs/progress/calendar/log.md` ·
  Rulings: `docs/progress/calendar/rulings.md`.
- Review routing: see the orchestrator prompt, SETUP step 2. It is confirmed at SETUP.
- Tripwire baselines: `check-hosts` — 10 hosts (`scripts/allowed-hosts.txt`). `check-engine` — 18 entries (`scripts/engine-limits-baseline.txt`, R-9).

## Gates and rules in force
- **Dependency graph.** Start a step only when its prerequisites are `passed`. Run independent
  steps in parallel, up to 3 slots. Serialize hotspot steps, even across lanes.
- **Evidence.** One step per fresh worker. The reviewer re-runs Verify. A row is `passed` only
  with a step record that cites the reviewer's evidence.
- **Read-only.** Existing tests, the steps doc and the Verify blocks are read-only. No stubs. The
  mail scope tests in `oauth/mod.rs` are never edited.
- **Loop contract** (`docs/loop-contract.md`, binding). Two review rounds per slice, and no third.
  After round 2, an open MEDIUM is filed and the step merges; an open HIGH goes to the adviser.
  At most 6 findings per fix brief.
- **Severity routing.** LOW is filed as a GitHub issue labelled `calendar,low`, or goes to the
  record's Deferred section when there is no `gh`. A weakened test is always HIGH. A red Verify
  always blocks.
- **Engine checks.** They need webkit2gtk. If a worker could not run them, the integrator runs
  them before merging; no merge happens without them.
- **Human gates:**
  - the P3 expansion review;
  - S11's plan review (sign-in code);
  - S18's wording "go";
  - S19, live accounts, which the human runs.
- **Never:** push to main, force-push, release, or edit `CHANGELOG.md`.
- **Window cap.** Pause at unapplied deploy deltas ≥ 3, or ≥ 8 steps since the last
  `review/calendar-<n>` tag.
- **Approval scope in force (2026-12-14, the human):** "start implementing, keep picking up steps
  until all done without interruption; take decisions based on your recommendations unless
  extremely mission critical or costs money; use the adviser for hard decisions; do the paperwork;
  never push until all done." Local commits on calendar branches are covered. Pushing is not,
  until every step is done. See ruling R-1 for the gates this replaces.

## ⚠️ Deferred verification gate (before S19)
- S11: live Google and Microsoft calendar consent, after the manual console deltas are applied.
- S12, S13, S14: each provider against a real account (S19 checklist).
- S14: a CalDAV server other than Radicale (Fastmail or iCloud).

## Window
Last review checkpoint: review/calendar-2 at `8c0a21c` · Steps since: 5 / 8 · Unapplied deploy deltas: 3 / 3 (R-18: collected for the end) · Deferred LOW: 117 (S0 6, S1 4, S2 6, S3 3, S4 2, S5 6, S6 6, S11 6, S11B 4, S12 5, S13 4, S7 4, S14 10, S8 5, S15 6, S9 6, S10 7, S12B 3, S16 8, S13B 8, S17 8) · Open MEDIUM: 0

## Status
| Step | Title | Status | Att. | SHA | Record | Note |
|------|-------|--------|------|-----|--------|------|
| S0 | Harness: UI port per worktree, bootstrap, tripwires, loop tooling, agents | passed | 2 | `a9d578b` | [S0](progress/calendar/steps/S0.md) | 6 LOW deferred; R-9 |
| S1 | Calendar tables and DB layer | passed | 2 | `5410d6c` | [S1](progress/calendar/steps/S1.md) | 4 LOW deferred |
| S2 | iCalendar subset parse/write | passed | 2 | `3b12746` | [S2](progress/calendar/steps/S2.md) | 7 LOW deferred |
| S3 | Date and layout library | passed | 2 | `a94ff70` | [S3](progress/calendar/steps/S3.md) | 1 MEDIUM → S7; 3 LOW deferred |
| S4 | Read commands, CalendarApi, sample data | passed | 2 | `cd95a7c` | [S4](progress/calendar/steps/S4.md) | 2 LOW deferred |
| S5 | Mail/Calendar switch, shell, sidebar, toolbar | passed | 2 | `e50463e` | [S5](progress/calendar/steps/S5.md) | 2 MEDIUM → S6; 6 LOW deferred |
| S6 | Month view + Up next | passed | 2 | `e266dda` | [S6](progress/calendar/steps/S6.md) | S5 MEDIUMs closed; 6 LOW deferred |
| S7 | Week and day views | passed | 2 | `e2ac5fc` | [S7](progress/calendar/steps/S7.md) | S3 MEDIUM closed; 1 MEDIUM → S8 (R-25); 4 LOW deferred |
| S8 | Agenda + narrow window | passed | 2 | `daa7b7f` | [S8](progress/calendar/steps/S8.md) | S7 MEDIUM closed; focus fixed app-wide; 5 LOW deferred |
| S9 | Event details + RSVP | passed | 2 | `1d68939` | [S9](progress/calendar/steps/S9.md) | HIGH fixed; 1 MEDIUM → S10 (R-27); 6 LOW deferred |
| S10 | New/edit event dialog | passed | 2 | `9157542` | [S10](progress/calendar/steps/S10.md) | S9 MEDIUM closed; 7 LOW deferred |
| S11 | Calendar consent and scopes | passed | 2 | `460a071` | [S11](progress/calendar/steps/S11.md) | 6 LOW deferred; 2 manual deltas |
| S11B | Calendar switch per account: table, token, connect/disconnect/status | passed | 2 | `669d5a4` | [S11B](progress/calendar/steps/S11B.md) | 4 LOW deferred (1 pre-existing mail race) |
| S12 | Google Calendar read + shared provider helpers | passed | 2 | `e9f2952` | [S12](progress/calendar/steps/S12.md) | 5 LOW deferred |
| S12B | Google Calendar writes | passed | 2 | `d750793` | [S12B](progress/calendar/steps/S12B.md) | 1 MEDIUM → S13B (R-34); 3 LOW deferred |
| S13 | Graph calendar read | passed | 1 | `b7e8bf6` | [S13](progress/calendar/steps/S13.md) | 4 LOW deferred |
| S13B | Graph calendar writes | passed | 2 | `f764ac0` | [S13B](progress/calendar/steps/S13B.md) | S12B MEDIUM closed; R-35 jiff; 8 LOW deferred |
| S14 | CalDAV read + connect for password accounts | passed | 1 | `4115fe9` | [S14](progress/calendar/steps/S14.md) | 10 LOW (4 → S14B, 1 → S15, 1 → S16); CI delta |
| S14B | CalDAV writes (patch, not rewrite) | in_progress | 0 | — | — | security reviewer |
| S15 | Calendar task, refresh, status and events | passed | 2 | `e26c464` | [S15](progress/calendar/steps/S15.md) | 6 LOW (2 → S15B) |
| S15B | Writes go to the provider, then the cache | pending | 0 | — | — | |
| S16 | Interface for connecting, status, live updates | passed | 2 | `c36c916` | [S16](progress/calendar/steps/S16.md) | 8 LOW deferred; R-30 applied |
| S17 | Desktop reminders | passed | 2 | `4db4635` | [S17](progress/calendar/steps/S17.md) | R-36; 8 LOW deferred |
| S18 | Privacy pages, site, setup docs | pending | 0 | — | — | wording go: adviser (R-1) |
| S19 | Live accounts checklist | pending | 0 | — | — | human runs |

## Open work (steps not yet passed)
- **S14B** — round-1 fixes running (HIGH: non-IANA TZID series edit).

## Active CARRY-FORWARD
- From S8 → later UI steps: use shownCalendarMode; never reintroduce outline-none with a focus-visible outline (styles.css:61).
- From S3 → later UI steps: use src/lib/calendar/*; calendar UI specs are `calendar*.spec.ts` (run in tz-berlin and tz-la).
- From S17 → S18: reword the notify_details label; it now also hides event titles.
- From S11 → S18: the ignored `privacy_pages_name_every_scope` reads every *_SCOPE, so PRIVACY.md and docs/privacy.html must also name IMAP.AccessAsUser.All and SMTP.Send.
- From S10 → S12B, S13B, S14B, S15B: draft contract — repeat None keeps the series rule; description, guests_can_invite, visibility and reminder None keep the provider's value (R-31; reminder "none" removes it, R-33); test it per provider.
- From S9 → S15B: respond_to_event sends to the provider.
- From S0 → all: run `scripts/calendar-init.sh` per worktree (sets HANKOMAIL_UI_PORT); new over-limit engine code fails check.sh.
- From S4 → later UI steps: sample week Mon 7–Sun 13 Dec 2026 — overlap Thu 16:00/16:30, Lisbon Sat 12–Wed 16 excl., "Lantern Day" holiday Tue 8, busy Friday; account 2's Work calendar hidden.
- From S14 → S14B: move caldav.rs's statement-level #[cfg(test)] out of client(); unfold before repeats(); require ≥ 2 domain labels; fixtures for RDATE, all-day RECURRENCE-ID, mixed date/UTC; test Dav::send's origin guard once writes use it.
- From S15 → S15B: tests for the prune guard and calendar_of's account check; delete task.rs:95; writes use the round identity guard.
- From S2 → S14B: write CalDAV times in UTC.
- From S13B → S14B: use remote::local_time (R-35) so CalDAV rules follow the local weekday; remote::has_link for the link check.
- From S13 → S13B: reuse graph_calendar's next-link and error helpers; tighten follow() to the base path prefix.
- From S11B, S12 → S12B–S15B: calendar access only via sessions::calendar_secret and calendar::remote; never touch state.tokens.

## Deferred removals
| Added by | What stays | Still needed by | Removed in |
|---|---|---|---|
| S12 | `#![cfg_attr(not(test), allow(dead_code))]` in the provider modules | S15 (callers) | S15 (`e26c464`) |
| S12B | `cfg_attr(not(test), allow(dead_code))` in calendar/google/write.rs:4 and on remote.rs's Target, rrule, place_video_link | S15B (callers) | — |
| S13B | same allow in graph_calendar/write.rs and on remote::has_link, remote::local_time | S15B (callers) | — |

## Learnings (≤ 15, curated)
- Playwright reuses any server on port 1420; parallel worktrees must set `HANKOMAIL_UI_PORT` (S0).
- This cloud container has no webkit2gtk-4.1; `scripts/calendar-init.sh` installs it.
- progress-lint errors on uncommitted tracked changes; run it after committing (S0).
- Never run a filtered `cargo test` from src-tauri/: .cargo/config.toml sets TS_RS_EXPORT_DIR and ts-rs rewrites src/backend/generated.ts with only the matched types. Use --manifest-path from the root (S12).

## Promotions (review checkpoints — `review/calendar-<n>`; nothing merges to main in this run)
| Tag | SHA | Steps | promote-check | Brief |
|---|---|---|---|---|
| review/calendar-1 | `b216519` | S0–S5, S11, S11B | PROMOTABLE (doc-truth after fixes) | local tag only; nothing pushed (R-18) |
| review/calendar-2 | `8c0a21c` | S6, S12, S13, S7, S14, S8, S15, S9 | NOT PROMOTABLE by the script: only item 5 (test edits) fails — commands.txt +3 / events.txt +2 (additions), layout.test.ts import (S7), state/calendar.test.ts additions, Icon.test.tsx count (R-23), calendar-shell literal (R-26); all sanctioned, needs the human's explicit acceptance before promotion. Doc-truth PASS after fixes. | local tag only; nothing pushed (R-18) |
