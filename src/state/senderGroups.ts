// Sender groups (frames 7c–7f): opening and closing them from the keyboard, and their actions,
// which act on all of the sender's mail in the view, read from the engine, not only the loaded pages.
import { backend, type ListOnly } from "../backend";
import type { DrawnRow } from "../lib/listOrder";
import { currentFolder } from "./accounts";
import { currentRow, drawnRows, kindsShown } from "./listOrder";
import type { Slice } from "./types";

export interface SenderGroupsSlice {
  /** A group's mail in the view as the engine last listed it, by the group's key. */
  groupMail: Record<string, number[]>;
  /** Resolve the current group, excluding pins. An unresolved group cannot be acted on. */
  groupIds: (key: string, only?: "unread") => Promise<number[]>;
  /** Mark all read, Archive all or Delete all, from a group's row, header or menu. */
  actOnGroup: (key: string, action: "read" | "archive" | "delete") => Promise<void>;
  /** The messages these drawn rows stand for, a group's row all of its mail. */
  rowIds: (rows: DrawnRow[]) => Promise<number[]>;
  /** Tick every drawn row ("Select all"), a group with all of its mail. */
  selectAllRows: () => Promise<void>;
  /** Tick or untick all of a group's mail from its circle. */
  checkGroup: (key: string) => Promise<void>;
  /** What dragging a group's row carries: its loaded mail and what the engine listed. */
  dragIds: (key: string) => number[];
  /** Left (false): from a group's message to its header, or close the header's group. Right or
   * Enter (true): open the header's group. */
  foldGroup: (open: boolean) => void;
}

export const createSenderGroups: Slice<SenderGroupsSlice> = (set, get) => {
  const drawn = (key: string) => {
    const rows = drawnRows(get());
    const exact = rows.find(r => r.group === key);
    if (exact) return exact;
    // Address-only callers can resolve a single unambiguous group.
    const matches = rows.filter(r => r.group && r.message.fromAddress.toLowerCase() === key);
    return matches.length === 1 ? matches[0] : undefined;
  };
  return {
    groupMail: {},
    groupIds: async (key, only) => {
      const s = get();
      const row = drawn(key);
      if (!row?.group) return [];
      const group = row.group;
      const current = () => get().items === s.items && get().pinned === s.pinned && drawn(group)?.group === group;
      const abort = () => {
        set(x => ({groupMail: {...x.groupMail, [group]: []}}));
        return [];
      };
      const mine = only ? row.ids.filter((id) => s.items.find((m) => m.id === id)?.unread) : row.ids;
      const folder = currentFolder(s);
      if (!folder) return abort();
      const focused = !s.narrow && s.settings.focused_inbox === "on" && folder.role === "inbox" ? s.tab === "focused" : null;
      const ask = (o: ListOnly | null) => backend.listSenderIds(folder.id, focused, o, row.message.fromAddress);
      try {
        let ids = await ask(s.only === "all" ? null : s.only);
        if (only) {
          const unread = new Set(await ask("unread"));
          ids = ids.filter((id) => unread.has(id));
        }
        // On the Other tab a group is the sender's mail of one kind.
        if (!current()) return abort();
        if (kindsShown(s)) {
          await get().loadKinds(ids);
          const kinds = get().kinds;
          if (get().kindsFailed || !kinds[row.message.id] || ids.some(id => !kinds[id])) return abort();
          ids = ids.filter(id => kinds[id] === kinds[row.message.id]);
        }
        if (s.label) {
          const labelled = await backend.messageMetadata(ids);
          if (labelled.length !== ids.length) return abort();
          ids = labelled.filter(r => r[3].includes(s.label!)).map(r => r[0]);
        }
        if (!current()) return abort();
        const pinned = new Set(s.settings.pinned_top !== "off" ? s.pinned.map((m) => m.id) : []);
        // Browser previews can supply loaded rows outside the sample dataset.
        const members = backend.real || s.label ? ids : [...mine, ...ids];
        const all = [...new Set(members)].filter((id) => !pinned.has(id));
        if (!only) set((x) => ({ groupMail: { ...x.groupMail, [group]: all } }));
        return all;
      } catch (e) {
        console.error("list_message_ids failed", e);
        return !backend.real && key !== group && !s.label && current() ? mine : abort();
      }
    },
    actOnGroup: async (key, action) => {
      const ids = await get().groupIds(key, action === "read" ? "unread" : undefined);
      if (!ids.length) return;
      if (action === "read") return get().markMany(ids, false);
      await (action === "archive" ? get().moveMessages(ids, { role: "archive" }) : get().deleteMessages(ids));
    },
    rowIds: async (rows) => {
      const before = get();
      const sets = await Promise.all(rows.map(r => r.group ? get().groupIds(r.group) : r.ids));
      if (before.items !== get().items || sets.some(ids => !ids.length)) return [];
      return [...new Set(sets.flat())];
    },
    selectAllRows: async () => set({ selected: await get().rowIds(drawnRows(get())) }),
    checkGroup: async (key) => get().checkMessage(await get().groupIds(key)),
    dragIds: (key) => {
      const row = drawn(key);
      if (!row?.group) return [];
      const s = get();
      const excluded = new Set(s.settings.pinned_top === "off" ? [] : s.pinned.map(m => m.id));
      if (s.label) for (const m of s.items) {
        if (!m.categories.includes(s.label)) excluded.add(m.id);
      }
      const ids = (s.groupMail[row.group] ?? row.ids).filter(id => !excluded.has(id));
      if (!kindsShown(s)) return ids;
      const kind = s.kinds[row.message.id];
      if (!kind || row.ids.some(id => !s.kinds[id])) return [];
      return ids.filter(id => s.kinds[id] === kind);
    },
    foldGroup: (open) => {
      const s = get();
      const { rows, at } = currentRow(s);
      const row = rows[at];
      if (row?.child) return void (!open && s.selectMessage(rows.find((r) => r.group === row.child)!.message.id));
      if (row?.group && s.openSenders.includes(row.group) !== open) s.toggleSender(row.group);
    },
  };
};
