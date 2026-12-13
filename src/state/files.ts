// Attached files: how far their reading is, and whether the AI may be sent their text.
import { backend, errorText } from "../backend";
import type { FilesProgress } from "../types";
import type { Slice } from "./types";

export interface FilesSlice {
  filesProgress: FilesProgress | null;
  loadFilesProgress: () => Promise<void>;
  /** The user is being asked whether the AI may read attached files. The setting is `ai_files`, "on" or "off". */
  readFilesAsked: boolean;
  askReadFiles: () => void;
  /** The user agreed: the only way the setting is switched on. */
  agreeReadFiles: () => Promise<void>;
  declineReadFiles: () => void;
  stopReadFiles: () => Promise<void>;
}

export const createFiles: Slice<FilesSlice> = (set, get) => {
  // Shown as changed only once it is stored: the switch must not say "off" while files are still sent.
  const store = async (value: "on" | "off") => {
    try {
      await backend.setSetting("ai_files", value);
      set((s) => ({ settings: { ...s.settings, ai_files: value } }));
    } catch (e) {
      get().showToast(errorText(e));
    }
  };
  return {
    filesProgress: null,
    loadFilesProgress: async () => set({ filesProgress: await backend.filesProgress().catch(() => null) }),
    readFilesAsked: false,
    askReadFiles: () => set({ readFilesAsked: true }),
    agreeReadFiles: async () => {
      if (!get().readFilesAsked) return;
      set({ readFilesAsked: false });
      await store("on");
    },
    declineReadFiles: () => set({ readFilesAsked: false }),
    stopReadFiles: () => store("off"),
  };
};
