// Attached files: how far their reading is, whether the AI may be sent their text, and the one in the viewer.
import { backend, errorText } from "../backend";
import type { AttachmentPage, AttachmentText, FilesProgress } from "../types";
import type { Slice } from "./types";

/** An attached file, by its message and its position in it. */
export interface AttachedFile {
  messageId: number;
  index: number;
  name: string;
}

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
  /** The file shown in the viewer. */
  viewed: AttachedFile | null;
  viewFile: (file: AttachedFile) => void;
  /** A page of the PDF in the viewer, or why it cannot be shown. */
  drawPage: (file: AttachedFile, page: number, width: number) => Promise<AttachmentPage | string>;
  /** What the file in the viewer says, or why it cannot be shown. */
  readFile: (file: AttachedFile) => Promise<AttachmentText | string>;
  closeFile: () => void;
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
  let loading: Promise<unknown> = Promise.resolve();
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
    viewed: null,
    viewFile: (file) => set({ viewed: file }),
    drawPage: (file, page, width) => {
      const drawn = backend.attachmentPage(file.messageId, file.index, page, width).catch(errorText);
      loading = drawn;
      return drawn;
    },
    readFile: (file) => {
      const read = backend.attachmentText(file.messageId, file.index).catch(errorText);
      loading = read;
      return read;
    },
    closeFile: () => {
      const file = get().viewed;
      set({ viewed: null });
      // A file still on its way would bring the file back into the engine's memory.
      if (file) void loading.then(() => backend.closeAttachment(file.messageId, file.index));
    },
  };
};
