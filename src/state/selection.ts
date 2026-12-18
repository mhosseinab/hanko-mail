// The open message and the messages ticked for a bulk action.
import { currentRow, drawnRows, senderMail } from "./listOrder";
import type { Slice } from "./types";

export interface SelectionSlice {
  /** The message shown in the reading pane. */
  messageId: number | null;
  /** Messages ticked for a bulk action (always includes messageId when set by a click). */
  selected: number[];
  /** Ticking from the avatar circles: the list shows checks even for one message. */
  checking: boolean;
  /** Tick or untick a message from its circle, keeping the rest of a multi-selection; a folded row ticks all its messages. */
  checkMessage: (id: number | number[]) => void;
  /** The sender group whose header is selected: its mail is listed in the reading pane (their address, lower case). */
  senderGroup: string | null;
  senderKey: string | null;
  /** Open a message, or on the Other tab list its sender's mail when there are several; "message"
   * opens it all the same. `mode` "toggle" or "range" extends the selection instead (Ctrl- or Shift-click). */
  selectMessage: (id: number, mode?: "single" | "toggle" | "range" | "message") => Promise<void>;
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
  senderGroup: null,
  senderKey: null,

  checkMessage: (id) =>
    set((s) => {
      const base = s.checking || s.selected.length > 1 ? s.selected : [];
      const ids = Array.isArray(id) ? id : [id];
      const selected = base.includes(ids[0]) ? base.filter((x) => !ids.includes(x)) : [...base, ...ids.filter((x) => !base.includes(x))];
      return { selected, checking: selected.length > 0 };
    }),

  selectMessage: async (id, mode = "single") => {
    if (mode === "toggle") {
      set((s) => ({ selected: s.selected.includes(id) ? s.selected.filter((x) => x !== id) : [...s.selected, id] }));
      return;
    }
    if (mode === "range") {
      // A range of rows as drawn; a sender group's row brings all of its mail.
      const rows = drawnRows(get());
      const at = (x: number) => rows.findIndex((r) => r.ids.includes(x));
      const [a, b] = [at(get().messageId ?? id), at(id)].sort((x, y) => x - y);
      if (a >= 0) set({ selected: await get().rowIds(rows.slice(a, b + 1)) });
      return;
    }
    const order = get().visibleMessages();
    const group = mode === "single" && !get().narrow ? senderMail(get(), id) : null;
    set({ messageId: id, selected: [id], checking: false, draft: null, askMax: false, senderGroup: group?.[0].fromAddress.toLowerCase() ?? null, senderKey: group ? drawnRows(get()).find(r => r.message.id === id)?.group ?? null : null });
    if (group) return get().clearDetail();
    await get().openDetail(id, order.find((m) => m.id === id), order);
  },

  closeMessage: () => {
    get().clearDetail();
    set({ messageId: null, selected: [], checking: false, draft: null, senderGroup: null, senderKey: null });
  },

  step: (direction) => {
    // From a group's header into its open messages, each opened as a message.
    const { rows, at } = currentRow(get());
    const next = rows[at === -1 ? 0 : at + direction];
    if (next) void get().selectMessage(next.message.id, next.child ? "message" : "single");
  },

  targets: () => {
    const { selected, messageId, senderKey, checking } = get();
    if (senderKey && !checking && selected.length <= 1 &&
        (messageId === null || !senderMail(get(), messageId, senderKey))) return [];
    return selected.length > 0 ? selected : messageId !== null ? [messageId] : [];
  },
});
