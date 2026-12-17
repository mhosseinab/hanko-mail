// Follow-up reminders: the open message's reminder and how many sent messages wait for a reply.
import { backend, errorText } from "../backend";
import type { FollowUp } from "../types";
import type { Slice } from "./types";

export interface FollowUpsSlice {
  /** The reminder of the message `id`, as last read. */
  followUp: { id: number; value: FollowUp | null } | null;
  loadFollowUp: (id: number) => Promise<void>;
  /** Remind about a sent message at `at`, or stop with null. */
  setFollowUp: (id: number, at: number | null) => Promise<void>;
  /** Sent messages past their reminder with no reply (the Follow up view's count). */
  followUpsWaiting: number;
  loadFollowUpsWaiting: () => Promise<void>;
}

export const createFollowUps: Slice<FollowUpsSlice> = (set, get) => ({
  followUp: null,
  loadFollowUp: async (id) => set({ followUp: { id, value: await backend.followUpOf(id) } }),
  setFollowUp: async (id, at) => {
    try {
      await backend.setFollowUp(id, at);
      await Promise.all([get().loadFollowUp(id), get().loadFollowUpsWaiting()]);
      if (at === null && get().folderId === -10) await get().refresh();
      else if (at !== null) get().showToast("You will be reminded if nobody replies by then.");
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  followUpsWaiting: 0,
  loadFollowUpsWaiting: async () => set({ followUpsWaiting: await backend.followUpsWaiting() }),
});
