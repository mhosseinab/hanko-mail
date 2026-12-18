import { backend, errorText, type UpdateAvailable } from "../backend";
import type { Slice } from "./types";

export interface UpdatesSlice {
  update: UpdateAvailable | null;
  updatePhase: "idle" | "downloading" | "saving" | "installing";
  updatePercent: number | null;
  restartRequested: boolean;
  updateError: string | null;
  downloadedVersion: string | null;
  dismissedVersion: string | null;
  receiveUpdate: (update: UpdateAvailable | null) => void;
  dismissUpdate: () => void;
  checkUpdate: () => Promise<void>;
  prepareUpdate: () => Promise<void>;
  installUpdate: () => Promise<void>;
}

export const createUpdates: Slice<UpdatesSlice> = (set, get) => {
  let downloading: Promise<void> | null = null;

  async function download(version: string) {
    set({ updatePhase: "downloading", updatePercent: null, updateError: null });
    try {
      await backend.downloadUpdate(version, (updatePercent) => set({ updatePercent }));
      set({ downloadedVersion: version });
    } catch (e) {
      if (get().update?.version === version) set({ updateError: errorText(e), dismissedVersion: null });
    } finally {
      downloading = null;
      set({ updatePhase: "idle" });
    }
  }

  return {
    update: null,
    updatePhase: "idle",
    updatePercent: null,
    updateError: null,
    restartRequested: false,
    downloadedVersion: null,
    dismissedVersion: null,
    receiveUpdate: (update) => {
      if (update?.version !== get().update?.version) set({ updateError: null, downloadedVersion: null });
      set({ update });
      if (get().ready) void get().prepareUpdate();
    },
    dismissUpdate: () => set({ dismissedVersion: get().update?.version ?? null }),
    checkUpdate: async () => {
      try {
        const update = await backend.checkUpdate();
        get().receiveUpdate(update);
        if (!update) get().showToast("This is the newest version.");
      } catch (e) {
        get().showToast(errorText(e));
      }
    },
    prepareUpdate: async () => {
      const { settings, update, downloadedVersion, updatePhase } = get();
      if (settings.update_download !== "on" || settings.update_check === "off" ||
          update?.how !== "install" || downloadedVersion === update.version || updatePhase !== "idle") return;
      downloading = download(update.version);
      await downloading;
    },
    installUpdate: async () => {
      const { update, downloadedVersion } = get();
      if (get().restartRequested || update?.how !== "install") return;
      const version = update.version;
      set({ updateError: null, dismissedVersion: null, restartRequested: true });
      try {
        if (downloadedVersion !== version) {
          downloading ??= download(version);
          await downloading;
        }
        if (get().dismissedVersion === version || get().downloadedVersion !== version || get().update?.version !== version) return;
        // A recipient can still be in the text field when a background download finishes.
        if (typeof document !== "undefined" && document.activeElement instanceof HTMLElement) document.activeElement.blur();
        // The installer can exit immediately on Windows. Do not start it until all writes succeed.
        set({ updatePhase: "saving" });
        await get().flushDrafts();
        if (get().update?.version !== version) return;
        set({ updatePhase: "installing" });
        await backend.installUpdate(version);
        set({ update: null, downloadedVersion: null });
      } catch (e) {
        if (get().updatePhase === "saving") {
          set({ updateError: "Couldn’t save a draft. HankoMail stayed open. Check your storage and try again." });
        } else {
          set({ downloadedVersion: null, updateError: errorText(e) });
        }
      } finally {
        set({ updatePhase: "idle", restartRequested: false });
      }
    },
  };
};
