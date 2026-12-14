# Calendar — Log

- 2026-12-14: SEEDED by the initializer — calendar-plan.md, calendar-implementation-steps.md,
  calendar-orchestrator-prompt.md, calendar-progress.md, this log, rulings.md, steps/.gitkeep.
  Forks decided with the user: Google + Microsoft + CalDAV in v1; full create/edit/invite;
  holidays from the provider. Next: SETUP, then S0.
- 2026-12-14: SETUP done — calendar/main at 9328870 from eb1490a; approval scope recorded; rulings
  R-1 (uninterrupted run; the adviser replaces mid-run human gates except S19) and R-2 (base
  branch). Worker slots 3. Installing webkit2gtk for engine checks. Next: S0.
- 2026-12-14: DISPATCH S0 (worker, attempt 1). DISPATCH S1, S2 early under R-3.
- 2026-12-14: BASELINE engine on calendar/main 6c52053: cargo test → exit 0 (lib 323 passed, 2 ignored; integration suites pass or skip without mail servers).
- 2026-12-14: S2 worker done (dc6192c on calendar/S2; self-reported 13 tests). Round 1 review dispatched (combined + security lens, R-4).
- 2026-12-14: S0 worker done (015c977 on calendar/S0). Round 1 review dispatched (combined + infra lens).
- 2026-12-14: S2 round 1 CHANGES_REQUESTED (HIGH ical.rs:221 duration overflow panics; MEDIUM ical.rs:300 tab dropped on write; 5 LOW deferred). Fixer dispatched.
- 2026-12-14: S1 worker done (8d7dfa1 on calendar/S1). Round 1 review dispatched (combined + migration/state lens). R-6 recorded.
- 2026-12-14: S2 PASSED (2 rounds; 7 LOW deferred). Merged 3b12746. Record: steps/S2.md. S1 round 1 PASS_WITH_ISSUES (MEDIUM db/calendar.rs:121 zero-length instance never matches); fixer dispatched with R-6.
- 2026-12-14: S1 PASSED (2 rounds; 4 LOW deferred). Merged 5410d6c. S0 round 1 PASS_WITH_ISSUES (MEDIUM check-engine.mjs:96 ';' in signature skips fn; MEDIUM check-hosts.sh:17 braces in strings keep skip mode); fixer dispatched (rebases on calendar/main, R-7).
- 2026-12-14: DISPATCH S4 (worker 1) — eligible on S1 (its S3 edge was removed in planning).
- 2026-12-14: S4 worker done (66390c6). Round 1 review dispatched (combined + contract lens). R-8 path fix.
- 2026-12-14: S4 round 1 PASS_WITH_ISSUES (MEDIUM no holiday event in the sample week; 3 LOW). Fixer 3b102a4; round 2 (driver, scoped) PASS. Merged cd95a7c. Record: steps/S4.md.
- 2026-12-14: S0 fixer 89d6948 (rebased, R-7 baseline); round 2 PASS (2 new LOW). Merge with S4 present grew lib.rs/run by the handler list → R-9 (handler list counts as one line; baseline shrank). Merged a9d578b. Record: steps/S0.md.
- 2026-12-14: DISPATCH S3 (worker 1, now unblocked by S0). DISPATCH P3 expansion planner (S11–S17 stubs; adviser approves per R-1).
- 2026-12-14: S3 worker done (1d1ef34; 47 tests). Round 1 review dispatched (combined + date/DST lens).
- 2026-12-14: S3 round 1 PASS_WITH_ISSUES (MEDIUM dates.ts:86 skipped wall time goes backward west of UTC — LA 02:30 → 01:30 PST, Santiago midnight). Fixer dispatched with 4 cheap LOWs; LOW tests/ui/summary.ts project name → carried to S5.
- 2026-12-14: S3 round 2 CHANGES_REQUESTED (MEDIUM layout.ts:41, introduced by the fix). Merged a94ff70 under the loop contract; MEDIUM carried to S7 (R-17). Record: steps/S3.md.
- 2026-12-14: P3 expansion done (planner); adviser APPROVE_WITH_AMENDMENTS (9 amendments) → R-10..R-16. Steps-doc edit dispatched. DISPATCH S5 (worker 1).
- 2026-12-14: steps doc expanded (3e8b239; 14 provider steps S11–S19 with S11B–S15B); identity match fixed to address-or-username; progress rows added. DISPATCH S11 (worker 1) beside S5.
- 2026-12-14: S11 worker done (f8e22b2; oauth 41 passed + 1 ignored; full cargo 370 passed; scope names checked against provider docs). Round 1: combined + separate security reviewer (R-4).
- 2026-12-14: S11 round 1 PASS_WITH_ISSUES from both reviewers (LOW only). Fixer for three fail-closed LOWs (Microsoft without refresh token; ASCII-only address match; empty logins). nOAuth LOW → S11B; scope-names-in-privacy LOW → S18. Deploy deltas recorded (2 manual).
- 2026-12-14: S5 worker done (2a86042; 150 UI tests). Round 1 PASS_WITH_ISSUES: 4 MEDIUM (keys ignored with a button focused; calendar-list error overwritten by events load; no switch at 700–1099 px; NarrowTop title/toolbar title cut at 600 px). Fixer dispatched (+ mini-month selected day). LOW: CalendarCheckbox duplicates Checkbox; mini-month 42 tab stops; New event aria-disabled; getState in render.
- 2026-12-14: S11 fixer 1ec4fab (3 fail-closed LOWs); round 2 driver PASS. Merged 460a071 (cargo lib 365; check ok; build 0). Record: steps/S11.md. R-18 (window cap → local checkpoints; deltas collected for the end). DISPATCH S11B (worker 1, security reviewer at review).
- 2026-12-14: S11B worker STOPPED before code: migration 0007 breaks S1's pinned schema_version 6; nOAuth fallback ineffective (no profile scope). Rulings R-19 (version literal 6→7), R-20 (Microsoft calendar token only from the mail refresh token), R-21 (calendar invalid_grant → CALENDAR_NOT_GRANTED). Spec note added; worker resumed. S5 fixer 7928644; round 2 dispatched.
- 2026-12-14: S5 round 2 CHANGES_REQUESTED (2 MEDIUM from the fix). Merged e50463e (check ok; build 0); MEDIUMs carried to S6 (R-22). Record: steps/S5.md. DISPATCH S6.
- 2026-12-14: S11B worker done (b413cfa; lib 383 passed; check.sh ok; build 0). Round 1: combined + security reviewers.
- 2026-12-14: S11B round 1: combined PASS_WITH_ISSUES (4 LOW); security PASS_WITH_ISSUES (MEDIUM save_consent lands on a reused account id; MEDIUM calendar_secret serves a stale token after remove/re-add or an in-flight renew; LOW pre-existing renewals-entry race, mail too). Fixer dispatched.
- 2026-12-14: S11B fixer a5cdb0c+622298d (same_account; calendar_secret gate; strict renew); round 2 security PASS_WITH_ISSUES (LOW only). Merged 669d5a4 (cargo lib 389; check ok; build 0). Record: steps/S11B.md. Window 8/8 → checkpoint review/calendar-1 (R-18). DISPATCH S12.
- 2026-12-14: S6 worker done (c9122f1 carried S5 MEDIUMs; 6140704 month view + Up next; 34 calendar-month tests; check ok; build 0). R-23 (icon count). Round 1 review dispatched.
- 2026-12-14: checkpoint 1: promote-check all PASS but doc-truth; doc-truth FAIL (ARCHITECTURE.md stale since S0; progress header counts; Open work; loop-contract refs to files not in repo). All fixed in this commit; tag review/calendar-1 on it.
- 2026-12-14: tagged review/calendar-1 at b216519 (PROMOTABLE). S6 round 1 PASS_WITH_ISSUES (MEDIUM Up next stays empty after Retry; MEDIUM Up next icons → R-23). S12 worker done (b4cb787; lib 407). Fixer S6 and review S12 dispatched.
- 2026-12-14: S12 round 1 PASS_WITH_ISSUES (7 LOW; vacuous cancelled test; generated.ts wipe is ts-rs + src-tauri/.cargo config, pre-existing). Small fix pass on the worker.
- 2026-12-14: S12 fix 3e2fd07; round 2 driver PASS. Merged e9f2952 (lib 408; check ok; build 0). Record: steps/S12.md. S6 fixer c4621f2 → round 2 dispatched. DISPATCH S13.
- 2026-12-14: S6 round 2 PASS_WITH_ISSUES (2 LOW). Merged e266dda (check ok; build 0); S5's MEDIUMs closed. Record: steps/S6.md. DISPATCH S7 (carries S3 MEDIUM, R-17).
- 2026-12-14: S13 worker done (6d303d9; 11 tests, 27 mutations caught; lib 419). Round 1 review dispatched. DISPATCH S14 beside S13 (plan: they run together).
- 2026-12-14: S13 round 1 PASS_WITH_ISSUES (5 LOW). Merged b7e8bf6 (lib 419; check ok; build 0). Record: steps/S13.md. S12B waits for S10 (draft type).
- 2026-12-14: S7 round 2 CHANGES_REQUESTED (MEDIUM all-day count, from the fix) → merged e2ac5fc per loop contract, MEDIUM carried to S8 (R-25); R-24 busy count. check ok; build 0. S14 worker done (cacf586); round 1 combined + security dispatched. DISPATCH S8.
- 2026-12-14: S14 round 1 combined + security PASS_WITH_ISSUES (LOW only). Merged 4115fe9 (cargo lib 438; check ok; build 0). CI delta in DEPLOY_DELTAS.md. Record: steps/S14.md. Removed worktrees of merged steps (disk 4.5 → 30 GB free). S14B waits for S12B (S10).
- 2026-12-14: DISPATCH S15 beside S8 (S12, S13, S14 passed).
- 2026-12-14: S8 worker stopped on the narrow-window conflict with S5's 600 px test → R-26; worker resumed to finish. Removed the S14 worktree.
- 2026-12-14: S8 round 2 PASS_WITH_ISSUES (LOW only). Merged daa7b7f (check ok; build 0). Record: steps/S8.md. S9 ready but held: it shares lib.rs, commands/calendar.rs and commands.txt with S15 (serialize hotspots).
- 2026-12-14: S15 round 1 MEDIUM (stale round writes into reused ids) → fixed 3e9c7f9; round 2 PASS_WITH_ISSUES (LOW only). Merged e26c464 (cargo lib 464; check ok; build 0). Record: steps/S15.md. DISPATCH S9 (hotspots free).
- 2026-12-14: S9 round 1 security CHANGES_REQUESTED (HIGH raw description) → fixed 2e39cbc; round 2 CHANGES_REQUESTED (MEDIUM popover stack re-order, from the fix) → merged 1d68939 per loop contract, MEDIUM carried to S10 (R-27). cargo lib 469; check ok; build 0. Steps since checkpoint 8/8 → checkpoint review/calendar-2 next.
- 2026-12-14: checkpoint 2 doc-truth audit FAIL → fixed: S2 LOW count is 6 (log entry above said 7; total 83), S13 → S13B carry-forward restored, stale carry-forwards removed, Deferred removals row for S12's dead_code allow, S14 delta type codified, tag commit described. Test edits flagged by promote-check item 5 (commands.txt, events.txt, layout.test.ts import, state/calendar.test.ts additions, Icon.test.tsx count R-23, calendar-shell literal R-26) accepted by the driver: each is sanctioned by a ruling or is additions only.
- 2026-12-14: checkpoint review/calendar-2 tagged at 8c0a21c (local). promote-check: all PASS except item 5 (sanctioned test edits; human to accept at the end). Window reset.
- 2026-12-14: S10 worker done (49c178e, 4babe54, 969f133, 5c84f78). R-28 (panel header order; S9 Tab-count literal). Round 1 combined+UI dispatched.
- 2026-12-14: S10 round-1 fixes 9b289c9; check.sh red only on S9's :229 More-absent proxy → R-29.
- 2026-12-14: S10 round 2 PASS_WITH_ISSUES (LOW only). Merged 9157542 (cargo lib 483; check ok; build 0). Record: steps/S10.md. DISPATCH S12B (engine) and S16 (UI) in parallel; S17 held behind S16 (shared files).
- 2026-12-14: S16 worker done (b2129ac); stopped on the CALENDAR_NEEDS_CALDAV literal pinned by S11B's test → R-30 (to apply in the fix pass). S16 round 1 combined+UI dispatched.
- 2026-12-14: S12B round 1 PASS_WITH_ISSUES (3 MEDIUM: guestsCanInvite/visibility switched off by edits, video link dropped silently, all-day BYDAY rule stuck after a series day move) → R-31; fixer dispatched.
- 2026-12-14: S12B R-31 blocked on S10's draft() helper literals → R-32, then R-32's reminder struct broke calendarWrites.test.ts:13 → R-33 (Reminder enum, "none" | number | null). Fixes cc8fd3f, e076e3f.
- 2026-12-14: S16 round-1 fixes 5518e0a (3 MEDIUM, focus LOW, R-30); round 2 dispatched.
- 2026-12-14: S12B round 2 PASS_WITH_ISSUES (1 MEDIUM from the fix: substring link check → S13B, R-34; 3 LOW). Merged d750793 (cargo lib 501; check ok; build 0). Record: steps/S12B.md. DISPATCH S13B (S14B follows, in order).
- 2026-12-14: S16 round 2 PASS_WITH_ISSUES (LOW only). Merged c36c916 (cargo lib 501; check ok; build 0). Record: steps/S16.md. DISPATCH S17 beside S13B.
- 2026-12-14: S13B worker done (6e534cb R-34, 1c9ba15 Graph writes); Question on UTC times → R-35 (jiff; Outlook events keep their zone) → c5f03e4. Round 1 combined dispatched.
- 2026-12-14: S17 worker done (cc1bd5a). Round 1 PASS_WITH_ISSUES (MEDIUM reminders lost after sleep — monotonic sleep; MEDIUM details switch disabled while mail notices off; 3 LOW) → fixer dispatched.
- 2026-12-14: stop-hook check.sh on calendar/main: composetools "signature button" failed once, then passed 3/3 alone (flake, mail test, not calendar).
- 2026-12-14: S13B round 1 PASS_WITH_ISSUES (MEDIUM series move by UTC seconds across DST; MEDIUM zones Graph may refuse; MEDIUM Teams body blob dropped; 8 LOW) → fixes bb4fa50 (UTC retry on TimeZoneNotSupportedException, Teams text prepended, attendees/subject omitted when unchanged, recurrence.rs split). Round 2 dispatched.
- 2026-12-14: S17 fix 2 blocked by notifications.spec.ts:26 → R-36 (event-title switch in the reminders card). Fixes 0c8a036, 1b051a5. Round 2 dispatched.
- 2026-12-14: stop-hook check.sh on calendar/main: actions "scrollbars fade" failed once, then 3/3 alone (second mail-test flake under parallel load; LOW, file at the end).
- 2026-12-14: S13B round 2 PASS_WITH_ISSUES (LOW only). Container restarted (exit 137) mid-verify; removed the unused ~/.cache/hankomail-target (22 GB). Merged f764ac0 (cargo lib 523; check ok; build 0). Record: steps/S13B.md. Stop-hook flakes so far: composetools signature, actions scrollbars, warnings Show images — each passed 3/3 alone at load ~12 (parallel suites).
- 2026-12-14: cleanup — removed merged/stale worktrees and 19 empty worktree-agent-* branches (all at origin/main cb8c2a4). DISPATCH S14B; S17 round 2 re-dispatched after the restart.
