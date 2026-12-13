// The connection to the user's own model server, for the AI settings.
import { backend, errorText } from "../backend";
import type { AiRequests, AiStatus } from "../types";
import type { Slice } from "./types";

type AiTab = "features" | "connection" | "privacy" | "memory" | "history";

export interface AiConnectionSlice {
  aiTab: AiTab;
  setAiTab: (tab: AiTab) => void;
  aiStatus: AiStatus | null;
  /** The last answer of Test connection ("Answered in 240 ms"), or its error. */
  aiTested: { ok: boolean; text: string } | null;
  loadAi: () => Promise<void>;
  aiSaveOwn: (server: string, model: string, key: string) => Promise<void>;
  /** Saves the form's server, model and key (Test checks what is typed), then asks the model. */
  aiTest: (own: { server: string; model: string; key: string }) => Promise<void>;
  /** "Preview a request": the review of a summary of the newest message, sending nothing. */
  aiPreviewSample: () => Promise<void>;
  /** The requests sent or held back in the last 30 days, newest first. */
  aiHistory: AiRequests | null;
  loadAiHistory: () => Promise<void>;
}

export const createAiConnection: Slice<AiConnectionSlice> = (set, get) => {
  const fail = (e: unknown) => (get().showToast(errorText(e)), false);
  const save = async (server: string, model: string, key: string) => {
    // The key goes only with the address it was typed for.
    if (!(await get().setSetting("ai_server", server.trim())) || !(await get().setSetting("ai_model", model.trim()))) return false;
    if (key) await backend.aiSetKey(key).catch(fail);
    await get().loadAi();
    return true;
  };
  return {
    aiTab: "features",
    setAiTab: (aiTab) => set({ aiTab }),
    aiStatus: null,
    aiTested: null,
    loadAi: async () => {
      set({ aiStatus: await backend.aiStatus().catch(() => null) });
    },
    aiSaveOwn: async (server, model, key) => {
      if (await save(server, model, key)) get().showToast("Your model is saved.");
    },
    aiHistory: null,
    loadAiHistory: async () => set({ aiHistory: await backend.aiRequests(500).catch(() => null) }),
    aiPreviewSample: async () => {
      const m = get().visibleMessages()[0] ?? get().items[0];
      if (!m) return void get().showToast("There is no message to preview a request with.");
      try {
        const preview = await backend.aiPreview({ kind: "summary", messageId: m.id, warned: false });
        if (preview.held) return void get().showToast(preview.held);
        // Only shown: whichever button is used, nothing is sent.
        set({ sendPreview: { ...preview, kind: "summary", scope: "1 message", answer: () => set({ sendPreview: null }) } });
      } catch (e) {
        fail(e);
      }
    },
    aiTest: async ({ server, model, key }) => {
      if (!(await save(server, model, key))) return;
      const t0 = performance.now();
      try {
        const text = await backend.aiTest();
        set({ aiTested: { ok: true, text: `Answered in ${Math.round(performance.now() - t0)} ms` } });
        get().showToast(text);
      } catch (e) {
        set({ aiTested: { ok: false, text: errorText(e) } });
      }
    },
  };
};
