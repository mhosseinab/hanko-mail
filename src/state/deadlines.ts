// Deadlines on messages: kept by message id for the list's chips and the reading pane's bar.
import { backend, errorText } from "../backend";
import type { Slice } from "./types";

export interface DeadlinesSlice {
  /** Due time (Unix seconds) by message id. */
  deadlines: Record<number, number>;
  loadDeadlines: () => Promise<void>;
  /** Set the deadline of these messages, or clear it with null. */
  setDeadline: (ids: number[], at: number | null) => Promise<void>;
}

export const createDeadlines: Slice<DeadlinesSlice> = (set, get) => ({
  deadlines: {},
  loadDeadlines: async () => set({ deadlines: Object.fromEntries((await backend.listDeadlines()).map((d) => [d.id, d.dueAt])) }),
  setDeadline: async (ids, at) => {
    try {
      await backend.setDeadline(ids, at);
      await get().loadDeadlines();
      if (at === null && get().folderId === -11) await get().refresh();
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
});
