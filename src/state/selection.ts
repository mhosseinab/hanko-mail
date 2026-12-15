// The open message and the messages ticked for a bulk action.
import type { Slice } from "./types";

export interface SelectionSlice {
  /** The message shown in the reading pane. */
  messageId: number | null;
  /** Messages ticked for a bulk action (always includes messageId when set by a click). */
  selected: number[];
  /** Ticking from the avatar circles: the list shows checks even for one message. */
  checking: boolean;
  /** Tick or untick a message from its circle, keeping the rest of a multi-selection. */
  checkMessage: (id: number) => void;
  /** Open a message. `mode` extends the selection instead (Ctrl- or Shift-click). */
  selectMessage: (id: number, mode?: "single" | "toggle" | "range") => Promise<void>;
  /** Leave the open message or draft, back to the list. */
  closeMessage: () => void;
  /** Move to the next (1) or previous (-1) message in the list. */
  step: (direction: 1 | -1) => void;
  /** The messages an action applies to: the ticked ones, or the open one. */
  targets: () => number[];
}

export const selectMessageId = (s: SelectionSlice) => s.messageId;
export const selectSelected = (s: SelectionSlice) => s.selected;

export const createSelection: Slice<SelectionSlice> = (set, get) => ({
  messageId: null,
  selected: [],
  checking: false,

  checkMessage: (id) =>
    set((s) => {
      const base = s.checking || s.selected.length > 1 ? s.selected : [];
      const selected = base.includes(id) ? base.filter((x) => x !== id) : [...base, id];
      return { selected, checking: selected.length > 0 };
    }),

  selectMessage: async (id, mode = "single") => {
    if (mode === "toggle") {
      set((s) => ({ selected: s.selected.includes(id) ? s.selected.filter((x) => x !== id) : [...s.selected, id] }));
      return;
    }
    const order = get().visibleMessages();
    if (mode === "range") {
      const ids = order.map((m) => m.id);
      const anchor = get().messageId ?? id;
      const [a, b] = [ids.indexOf(anchor), ids.indexOf(id)].sort((x, y) => x - y);
      if (a >= 0) set({ selected: ids.slice(a, b + 1) });
      return;
    }
    set({ messageId: id, selected: [id], checking: false, draft: null, askMax: false });
    await get().openDetail(id, order.find((m) => m.id === id), order);
  },

  closeMessage: () => {
    get().clearDetail();
    set({ messageId: null, selected: [], checking: false, draft: null });
  },

  step: (direction) => {
    const order = get().visibleMessages();
    const at = order.findIndex((m) => m.id === get().messageId);
    const next = order[at === -1 ? 0 : at + direction];
    if (next) void get().selectMessage(next.id);
  },

  targets: () => {
    const { selected, messageId } = get();
    return selected.length > 0 ? selected : messageId !== null ? [messageId] : [];
  },
});
