# Figma references

Read from the Figma file `bsfg3qgFBQND8NlUaHwe8k` ("HankoMail — Mail, thoughtfully
redesigned") on 2026-12-10, with the Figma connector's read tools only.
The pictures were exported again on 2026-12-11, after the file took the HankoMail
name and the round-seal logo; frame ids, sizes and the json files did not change.

- `<screen>.png`: the frame at 1×. `<screen>-dark.png`: its dark copy, for the
  screens whose json has a `darkFrame`. Overlays (snooze, move, source, labels,
  whats-new, shortcuts) are drawn with a drop shadow; Figma renders them 48 px
  larger, and the PNG is the frame cropped at (24, 16) out of that render.
- `<screen>.json`: the frame id, size, and for every node the plan's sections 6
  and 7 name inside that frame: `id, name, type, x, y, width, height,
  component`, with x and y relative to the frame. Text nodes add `textStyle`
  and `fill`; other nodes add `fill`, `stroke` (Figma variable names without
  the `color/` prefix, or a hex when unbound) and `radius`.
- `gallery.json` / `gallery.png`: page `3:3`; coordinates are page coordinates.
- `variables.json`: the 21 colours (light and dark, resolved through the
  primitives), spacing, radius and the ten text styles.
- `not-read.json`: plan ids that have no box of their own, with the reason.

Check: `node scripts/check-figma-refs.mjs`.

Re-export: follow `scripts/figma-export.md`. If the design changed, re-export
in a commit of its own that says so; never edit a reference to make a test pass.
