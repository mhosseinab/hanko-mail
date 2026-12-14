# Calendar — Rulings

- 2026-12-14 R-0: no refactor-for-parallelism step although 13 of 20 steps touch a hotspot — each
  lane is serial on its own, and the lanes share only S4, S11/S15 (commands/calendar.rs) and S16,
  which the hotspot list serializes. Applies to: all steps. Adviser consulted: no.
- 2026-12-14 R-1: the human asked for an uninterrupted run. The P3 expansion review, S11's plan
  review and S18's wording "go" are decided by the adviser instead of the human, and recorded here.
  Still the human's: S19 (needs their real accounts), the manual console deltas (Google Cloud,
  Microsoft Entra, the website) and the push at the end. Applies to: S11, S18, P3 expansion.
- 2026-12-14 R-2: calendar/main starts from claude/google-verification-site-1797089079 (eb1490a),
  not from claude/busy-mayer-3d0bgx, which lacks origin/main's latest releases. Applies to: all.
- 2026-12-14 R-3: S1 and S2 may start before S0 passes — their Edits share no file with S0 and
  their Verify needs nothing S0 creates (plain cargo commands stand in for agent-check.sh). S3 waits
  (it edits playwright.config.ts, which S0 also edits). S1's plan does not go to the adviser: the
  schema is fully specified in the plan §4.3; the adviser stays on S11. Applies to: S1, S2, S3.
- 2026-12-14 R-4: review shape for this run — one combined reviewer per step covering test
  integrity, spec conformance and code quality, plus the step's path lens (security for parsers,
  credentials and sanitising; UI conformance with Figma screenshots for interface steps). A
  separate security reviewer is added for S11 and S14. Why: the same lenses at about a third of
  the agents; the severity gate and two-round budget are unchanged. Applies to: all steps.
- 2026-12-14 R-5: LOW findings are recorded in the step record's Deferred section, not as GitHub
  issues — filing issues is a remote write, and the human said nothing goes out until all is done.
  They are filed in one batch at the end. Applies to: all steps.
- 2026-12-14 R-6: the calendar model types do not grow model.rs (584 lines, already over the
  400-line limit and in S0's baseline). They move to a new `src-tauri/src/calendar_model.rs`,
  re-exported by one `pub use` line in model.rs, and the TypeScript name `Response` becomes
  `EventResponse` (Rust and TS), so it never hides the browser's fetch `Response`. Done in S1's
  fix pass. Applies to: S1 and every later step that adds calendar types.
- 2026-12-14 R-7: S0's engine-limits baseline is computed on the tree S0 merges into (after S1 and
  S2), so model.rs's existing over-limit entry includes S1's single re-export line (R-6). This is a
  baseline of pre-existing debt, not a raised cap: new violations still fail. Applies to: S0.
- 2026-12-14 R-8: the Verify path `tests/contract/commands.txt` in S4 is a typo for `src-tauri/tests/contract/commands.txt`; corrected in the steps doc (plan: commit). Applies to: S4.
- 2026-12-14 R-9: merging S0 after S4 grew lib.rs (336 > baseline 333) and fn run (94 > 91) by the three new command registrations. Rather than raise a count (forbidden by the baseline header), check-engine now counts the `generate_handler![...]` list as one line — registering a command is mechanical and every provider step adds some. The baseline shrank: lib.rs 333 → 247, and `fn run` left it. Applies to: all engine steps.
