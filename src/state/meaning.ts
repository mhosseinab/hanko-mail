// Search by meaning, for the AI settings. A model is chosen in two steps: `askMeaning` only proposes it, and
// nothing is downloaded or sent before the user agrees to what is then shown.
import { backend, errorText } from "../backend";
import { whenLong } from "../lib/whenLong";
import type { MeaningEstimate, MeaningModel, MeaningProposal, MeaningSavedServer, MeaningServer, MeaningStatus } from "../types";
import type { Slice } from "./types";

export interface MeaningSlice {
  meaning: MeaningStatus | null;
  meaningModels: MeaningModel[];
  /** The saved server, if any. Its key is never known here. */
  meaningServer: MeaningSavedServer | null;
  loadMeaning: () => Promise<void>;
  /** The choice that waits for the user, and for a server what it would be sent (null while that is counted). */
  meaningAsked: { choice: MeaningProposal; estimate: MeaningEstimate | null } | null;
  /** Proposes a model or a server. Changes nothing by itself. */
  askMeaning: (choice: MeaningProposal) => Promise<void>;
  /** The user agreed to `meaningAsked`: the only way a model is chosen. */
  agreeMeaning: () => Promise<void>;
  declineMeaning: () => void;
  /** What the server in use would be sent if everything was built again. Null while it is counted, or if it cannot be. */
  meaningEstimate: MeaningEstimate | null;
  loadMeaningEstimate: () => Promise<void>;
  /** How the last test of a server went. */
  meaningTested: { ok: boolean; text: string } | null;
  /** Sends one made-up sentence to the server as typed. Saves nothing. An empty key means the saved one. */
  testMeaningServer: (server: MeaningServer, key: string | null) => Promise<void>;
  /** Switches on. When the model is not on this computer it is proposed instead. */
  meaningOn: () => Promise<void>;
  meaningOff: () => Promise<void>;
  meaningReset: () => Promise<void>;
  meaningRemove: () => Promise<void>;
  /** Gives up a download or a change of model at any stage; the model in use stays. */
  cancelMeaningDownload: () => Promise<void>;
  /** The host of the server the user is asked about: may it be sent the text of attached files too? */
  meaningFilesAsked: string | null;
  /** Asks, when a server is used that this was not agreed to for. */
  askMeaningFiles: () => void;
  /** The user agreed for the server in `meaningFilesAsked`: the only way it is recorded. */
  agreeMeaningFiles: () => Promise<void>;
  declineMeaningFiles: () => void;
}

export const createMeaning: Slice<MeaningSlice> = (set, get) => {
  const change = async (call: Promise<MeaningStatus>) => {
    try {
      set({ meaning: await whenLong(call, (meaningChanging) => set({ meaningChanging })) });
    } catch (e) {
      get().showToast(errorText(e));
    }
  };
  /** Which models are here and which server is saved change with a choice. The status has its own events. */
  const refresh = async () => {
    const [meaningModels, meaningServer] = await Promise.all([backend.meaningModels().catch(() => get().meaningModels), backend.meaningServer().catch(() => get().meaningServer)]);
    set({ meaningModels, meaningServer });
  };
  return {
    meaning: null,
    meaningModels: [],
    meaningServer: null,
    loadMeaning: async () => {
      await Promise.all([backend.meaningStatus().then((meaning) => set({ meaning })).catch((e) => get().showToast(errorText(e))), refresh()]);
    },

    meaningAsked: null,
    askMeaning: async (wanted) => {
      // A copy: what is agreed to is what was shown, whatever the form does next.
      const choice: MeaningProposal = wanted.kind === "local" ? { kind: "local", id: wanted.id } : { kind: "server", address: wanted.address.trim(), model: wanted.model.trim(), key: wanted.key?.trim() || null };
      const asked = { choice, estimate: null };
      set({ meaningAsked: asked });
      if (choice.kind === "local") return;
      const current = () => get().meaningAsked === asked;
      try {
        const estimate = await backend.meaningServerEstimate();
        if (current()) set({ meaningAsked: { choice, estimate } });
      } catch (e) {
        if (!current()) return;
        set({ meaningAsked: null });
        get().showToast(errorText(e));
      }
    },
    agreeMeaning: async () => {
      const asked = get().meaningAsked;
      if (!asked || (asked.choice.kind === "server" && !asked.estimate)) return;
      set({ meaningAsked: null }); // it holds the key
      await change(backend.meaningChoose(asked.choice.kind === "local" ? asked.choice : { ...asked.choice, agreed: true }));
      await refresh();
    },
    declineMeaning: () => set({ meaningAsked: null }),

    meaningEstimate: null,
    loadMeaningEstimate: async () => {
      set({ meaningEstimate: null });
      set({ meaningEstimate: await backend.meaningServerEstimate().catch(() => null) });
    },

    meaningTested: null,
    testMeaningServer: async ({ address, model }, key) => {
      set({ meaningTested: null });
      const t0 = performance.now();
      try {
        await backend.meaningTestServer({ address: address.trim(), model: model.trim() }, key?.trim() || null);
        set({ meaningTested: { ok: true, text: `Answered in ${Math.round(performance.now() - t0)} ms` } });
      } catch (e) {
        set({ meaningTested: { ok: false, text: errorText(e) } });
      }
    },

    meaningOn: async () => {
      const { meaning, meaningModels } = get();
      if (meaning?.model === "server" || meaning?.modelHere) return change(backend.meaningOn());
      const model = meaningModels.find((m) => m.id === meaning?.model) ?? meaningModels.find((m) => m.recommended);
      if (model) await get().askMeaning({ kind: "local", id: model.id });
    },
    meaningOff: () => change(backend.meaningOff()),
    meaningReset: () => change(backend.meaningReset()),
    meaningRemove: async () => {
      await change(backend.meaningRemove());
      await refresh();
    },
    cancelMeaningDownload: () => change(backend.meaningCancelDownload()),

    meaningFilesAsked: null,
    askMeaningFiles: () => {
      const { meaning } = get();
      if (meaning?.model === "server" && !meaning.filesAgreed) set({ meaningFilesAsked: meaning.server });
    },
    agreeMeaningFiles: async () => {
      const { meaning, meaningFilesAsked } = get();
      set({ meaningFilesAsked: null });
      if (meaningFilesAsked && meaningFilesAsked === meaning?.server) await change(backend.meaningFilesAgreed());
    },
    declineMeaningFiles: () => set({ meaningFilesAsked: null }),
  };
};
