import { describe, expect, it } from "vitest";
import { KEYMAP } from "./keymap";
import { GROUPS, shortcutRows } from "../features/shortcuts/rows";

// R2-9 AC2: every binding of keymap.ts appears in the list, and nothing else does.
describe("shortcut list", () => {
  const rows = GROUPS.flatMap(([g]) => shortcutRows(KEYMAP, g));
  const shown = rows.flatMap((r) => r.keys.map((k) => `${r.label}: ${k.join("+")}`));
  const SHOWN: Record<string, string> = { Up: "↑", Down: "↓" };
  const expected = KEYMAP.map((b) => `${b.row ?? b.label}: ${b.keys.map((k) => SHOWN[k] ?? k).join("+")}`);

  it("lists every binding once", () => expect([...shown].sort()).toEqual([...expected].sort()));
  it("lists nothing else", () => expect(shown.length).toBe(KEYMAP.length));
  it("puts each binding under its group", () => {
    for (const b of KEYMAP) expect(shortcutRows(KEYMAP, b.group).some((r) => r.label === (b.row ?? b.label))).toBe(true);
  });
  it("joins the rows the design joins", () =>
    expect(shortcutRows(KEYMAP, "list")[0]).toEqual({ label: "Next or previous message", keys: [["↑"], ["↓"]] }));
});
