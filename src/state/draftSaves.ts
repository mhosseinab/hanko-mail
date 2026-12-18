import type { Draft } from "../types";
import type { Slice } from "./types";

export const SAVE_DELAY_MS = 1000;

export interface DraftSaves {
  touchDraft: (draft: Draft) => void;
  savePending: (seq: number) => Promise<number | undefined>;
  forgetPending: (seq: number) => void;
  flushDrafts: () => Promise<void>;
}

interface Pending {
  latest: Draft;
  timer?: ReturnType<typeof setTimeout>;
  writing?: Promise<number>;
}

// Keep edits until the corresponding write succeeds, even after leaving the composer.
// A second edit during the first insert must reuse the newly assigned draft id.
export const createDraftSaves: Slice<DraftSaves> = (set, get) => {
  const pending = new Map<number, Pending>();

  async function write(seq: number, entry: Pending): Promise<number> {
    const draft = entry.latest;
    const id = await get().saveDraft(draft);
    if (!pending.has(seq)) return id;
    const saved = entry.latest === draft;
    if (saved) pending.delete(seq);
    else entry.latest = { ...entry.latest, id };
    if (get().composeSeq === seq && get().draft) {
      set({ draft: { ...entry.latest, id }, draftSaved: saved });
    }
    return id;
  }

  async function savePending(seq: number) {
    let id: number | undefined;
    while (pending.has(seq)) {
      const entry = pending.get(seq)!;
      clearTimeout(entry.timer);
      entry.writing ??= write(seq, entry).finally(() => { entry.writing = undefined; });
      id = await entry.writing;
    }
    return id;
  }

  return {
    touchDraft: (draft) => {
      const seq = get().composeSeq;
      const entry: Pending = pending.get(seq) ?? { latest: draft };
      entry.latest = draft;
      pending.set(seq, entry);
      clearTimeout(entry.timer);
      entry.timer = setTimeout(() => {
        void savePending(seq).catch(() => get().showToast("Couldn’t save the draft. Your changes are still in HankoMail."));
      }, SAVE_DELAY_MS);
      set({ draft, draftSaved: false });
    },
    savePending,
    forgetPending: (seq) => {
      clearTimeout(pending.get(seq)?.timer);
      pending.delete(seq);
    },
    flushDrafts: async () => {
      const { draft, composeSeq } = get();
      // A mailto link, forward or suggested draft may already contain text before the first edit.
      if (draft && draft.id === undefined && !pending.has(composeSeq) &&
          (draft.to || draft.cc || draft.bcc || draft.subject || draft.html || draft.attachments.length)) {
        pending.set(composeSeq, { latest: draft });
      }
      while (pending.size) await savePending(pending.keys().next().value!);
    },
  };
};
