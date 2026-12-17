// Gatekeeper: first-time senders wait in the Screener until allowed or blocked.
import { backend, errorText } from "../backend";
import type { Slice } from "./types";

export interface ScreeningSlice {
  /** How many people wait in the Screener. */
  screenedCount: number;
  loadScreened: () => Promise<void>;
  setScreening: (on: boolean) => Promise<void>;
  /** Let this person reach the inbox; their waiting mail moves in. */
  allowSender: (address: string) => Promise<void>;
}

export const createScreening: Slice<ScreeningSlice> = (set, get) => ({
  screenedCount: 0,
  loadScreened: async () => set({ screenedCount: await backend.screenedSenders() }),
  setScreening: async (on) => {
    try {
      await backend.setScreening(on);
      set((s) => ({ settings: { ...s.settings, screen_new_senders: on ? "on" : "off" } }));
      await get().loadScreened();
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  allowSender: async (address) => {
    try {
      await backend.allowSender(address);
    } catch (e) {
      get().showToast(errorText(e));
      return;
    }
    await get().loadScreened();
    get().showToast(`${address} can now reach your inbox.`);
    await get().refresh();
  },
});
