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
