// The Outbox: messages that have not left, with Send now, Edit and Delete.
import { linkPlanDraft } from "./planDraft";
import { backend, errorText } from "../backend";
import type { Draft, OutboxItem, StoredDraft } from "../types";
import type { Slice } from "./types";

export interface OutboxSlice {
  outbox: OutboxItem[];
  /** The text of each message in the outbox, kept as a draft until it has left (Edit brings it back). */
  sending: StoredDraft[];
  /** The outbox message shown in the reading pane. */
  outboxOpen: number | null;
  openOutbox: (id: number | null) => void;
  loadOutbox: () => Promise<void>;
  /** Send an outbox message now. */
  undoSend: (id: number, draft: Draft, copyId?: number) => Promise<void>;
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
      const filing = get().outbox.find(o => o.id === id)?.filing;
      if (!(await backend.sendNow(id, filing))) get().showToast("It has already been sent.");
    } catch (e) {
      get().showToast(errorText(e));
    }
    await get().loadOutbox();
  },

  undoSend: async (id, draft, copyId) => {
    const kept = get().sending.find(d => d.outboxId === id);
    const draftId = copyId ?? kept?.id;
    if (backend.real && draftId === undefined) {
      get().showToast("No editable copy is available. Check Outbox and Sent.");
      return;
    }
    const restored = await backend.cancelSend(id, draftId).catch(e => {
      get().showToast(errorText(e));
      return null;
    });
    if (restored === null) return;
    if (!restored) {
      get().showToast("Too late: the message has already been sent.");
      return;
    }
    if (kept) set(s => ({ sending: s.sending.filter(d => d !== kept) }));
    const again = { ...(typeof restored === "string" ? JSON.parse(restored) as Draft : draft), id: draftId };
    const saved = await get().saveDraft(again);
    linkPlanDraft(get(), id, saved, true);
    set(s => ({ draft: { ...again, id: saved }, composeSeq: s.composeSeq + 1, draftSaved: true }));
  },

  editOutgoing: async (id) => {
    const copy = get().sending.find((d) => d.outboxId === id);
    if (!copy) {
      get().showToast("No editable copy is available. The message remains in Outbox.");
      return;
    }
    const restored = await backend.cancelSend(id, copy.id).catch(e => {
      get().showToast(errorText(e));
      return null;
    });
    if (restored === null) return;
    if (!restored) {
      get().showToast("This message could not be taken back. Check Outbox and Sent.");
      return;
    }
    set((s) => ({ sending: s.sending.filter((d) => d.outboxId !== id), outbox: s.outbox.filter((o) => o.id !== id), outboxOpen: null }));
    const { outboxId: _, ...draft } = typeof restored === "string" ? JSON.parse(restored) as Draft : copy;
    // The same stored draft, now an ordinary one again.
    const saved = await get().saveDraft({ ...draft, id: copy.id });
    linkPlanDraft(get(), id, saved, true);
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
