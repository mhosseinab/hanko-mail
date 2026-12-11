// The AI's memory (plan D09): notes about the writer and the people they write to, and the notes
// the model proposed (E4), which wait for Keep. Each change can be undone once.
import { backend, errorText } from "../backend";
import type { AiRemembered, ContactNotes } from "../types";
import type { Slice } from "./types";


export interface MemorySlice {
  memory: ContactNotes[];
  pendingNotes: AiRemembered[];
  loadMemory: () => Promise<void>;
  /** Replace one person's notes (or the writer's, `ABOUT_YOU`); offers Undo. */
  saveNotes: (address: string, notes: string[]) => Promise<void>;
  keepNote: (n: AiRemembered) => Promise<void>;
  dismissNote: (n: AiRemembered) => Promise<void>;
  undoMemory: () => Promise<void>;
}

export const createMemory: Slice<MemorySlice> = (set, get) => {
  const undoable = (text: string) => get().showToast(text, { label: "Undo", run: () => void get().undoMemory() });
  return {
    memory: [],
    pendingNotes: [],
    loadMemory: async () => {
      const [memory, pendingNotes] = await Promise.all([backend.contactsWithNotes().catch(() => []), backend.aiPendingNotes().catch(() => [])]);
      set({ memory, pendingNotes });
    },
    saveNotes: async (address, notes) => {
      try {
        await backend.setContactNotes(address, notes);
        await get().loadMemory();
        undoable("Memory saved");
      } catch (e) {
        get().showToast(errorText(e));
      }
    },
    keepNote: async (n) => {
      await backend.aiKeepNote(n.about, n.note).catch((e) => get().showToast(errorText(e)));
      await get().loadMemory();
      undoable("Note kept");
    },
    dismissNote: async (n) => {
      await backend.aiDismissNote(n.about, n.note).catch((e) => get().showToast(errorText(e)));
      await get().loadMemory();
    },
    undoMemory: async () => {
      const done = await backend.aiUndoMemory().catch(() => false);
      await get().loadMemory();
      get().showToast(done ? "Undone" : "Nothing to undo.");
    },
  };
};
