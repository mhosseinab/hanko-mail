# Calendar — Rulings

- 2026-12-14 R-0: no refactor-for-parallelism step although 13 of 20 steps touch a hotspot — each
  lane is serial on its own, and the lanes share only S4, S11/S15 (commands/calendar.rs) and S16,
  which the hotspot list serializes. Applies to: all steps. Adviser consulted: no.
