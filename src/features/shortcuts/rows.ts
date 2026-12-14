// The shortcut list's rows, made from the key table (app/keymap.ts) so they cannot drift from it.

export interface ShortcutBinding {
  keys: string[];
  label: string;
  group: "list" | "writing" | "everywhere" | "calendar";
  row?: string;
}

interface ShortcutRow {
  label: string;
  /** One entry per binding on the row; each is the keys pressed together. */
  keys: string[][];
}

export const GROUPS: [ShortcutBinding["group"], string][] = [
  ["list", "In the message list"],
  ["writing", "Writing"],
  ["everywhere", "Everywhere"],
  ["calendar", "In the calendar"],
];

const SHOWN: Record<string, string> = { Up: "↑", Down: "↓" };

export function shortcutRows(bindings: ShortcutBinding[], group: ShortcutBinding["group"]): ShortcutRow[] {
  const rows: ShortcutRow[] = [];
  for (const b of bindings.filter((x) => x.group === group)) {
    const label = b.row ?? b.label;
    const keys = b.keys.map((k) => SHOWN[k] ?? k);
    const row = rows.find((r) => r.label === label);
    if (row) row.keys.push(keys);
    else rows.push({ label, keys: [keys] });
  }
  return rows;
}
