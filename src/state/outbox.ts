// The Outbox (plan D26): messages that have not left, with Send now (E9), Edit and Delete.
import { backend, errorText } from "../backend";
import type { OutboxItem, StoredDraft } from "../types";
import type { Slice } from "./types";

export interface OutboxSlice {
  outbox: OutboxItem[];
  /** The text of each message in the outbox, kept as a draft until it has left (D26: Edit). */
  sending: StoredDraft[];
  /** The outbox message shown in the reading pane. */
  outboxOpen: number | null;
  openOutbox: (id: number | null) => void;
  loadOutbox: () => Promise<void>;
  /** Send an outbox message now (E9). */
  sendNow: (id: number) => Promise<void>;
  /** Take an outbox message back into the composer, as it was written. */
  editOutgoing: (id: number) => Promise<void>;
  /** Take an outbox message back and throw it away. */
  deleteOutgoing: (id: number) => Promise<void>;
}

export const selectOutbox = (s: OutboxSlice) => s.outbox;

export const createOutbox: Slice<OutboxSlice> = (set, get) => ({
  outbox: [],
  sending: [],
  outboxOpen: null,
  openOutbox: (outboxOpen) => set({ outboxOpen }),

  loadOutbox: async () => set({ outbox: await backend.listOutbox() }),

  sendNow: async (id) => {
    try {
      if (!(await backend.sendNow(id))) get().showToast("It has already been sent.");
    } catch (e) {
      get().showToast(errorText(e));
    }
    await get().loadOutbox();
  },

  editOutgoing: async (id) => {
    if (!(await backend.cancelSend(id))) {
      get().showToast("Too late: the message has already been sent.");
      return;
    }
    const copy = get().sending.find((d) => d.outboxId === id);
    set((s) => ({ sending: s.sending.filter((d) => d.outboxId !== id), outbox: s.outbox.filter((o) => o.id !== id), outboxOpen: null }));
    if (!copy) {
      get().showToast("Its text was not kept on this computer: the message is taken out of the Outbox.");
      return;
    }
    const { outboxId: _, ...draft } = copy;
    // The same stored draft, now an ordinary one again.
    const saved = await get().saveDraft({ ...draft, id: copy.id });
    get().clearDetail();
    set((s) => ({ draft: { ...draft, id: saved }, composeFocus: true, composeSeq: s.composeSeq + 1, draftSaved: true, messageId: null, selected: [] }));
  },

  deleteOutgoing: async (id) => {
    const copy = get().sending.find((d) => d.outboxId === id);
    if (!(await backend.cancelSend(id))) {
      get().showToast("Too late: the message has already been sent.");
      return;
    }
    set((s) => ({ sending: s.sending.filter((d) => d.outboxId !== id), outbox: s.outbox.filter((o) => o.id !== id), outboxOpen: null }));
    if (copy) await backend.deleteDraft(copy.id);
    get().showToast("Message deleted from the Outbox");
  },
});
