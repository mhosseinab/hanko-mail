// Translations of a message, while it is open: asked for when the user chooses, kept beside the original.
import { errorText } from "../backend";
import type { AiAnswer } from "../types";
import type { Slice } from "./types";

interface TranslationState {
  busy: boolean;
  /** The language asked for, by its English name. */
  to: string;
  result: AiAnswer | null;
  failed: string | null;
  /** True while the original is shown in place of the translation. */
  original: boolean;
}

export interface TranslationsSlice {
  /** Translations by message. */
  translations: Record<number, TranslationState>;
  /** `warned`: the message carries a warning; the engine then holds the request back unless allowed. */
  translate: (messageId: number, warned: boolean, to: string) => Promise<void>;
  /** Ends the translation; an answer that still comes is dropped. */
  stopTranslation: (messageId: number) => void;
  showOriginal: (messageId: number, shown: boolean) => void;
}

export const createTranslations: Slice<TranslationsSlice> = (set, get) => {
  const put = (messageId: number, v: TranslationState) => set((s) => ({ translations: { ...s.translations, [messageId]: v } }));
  const drop = (messageId: number) => set((s) => ({ translations: Object.fromEntries(Object.entries(s.translations).filter(([k]) => Number(k) !== messageId)) }));
  /** Each run has its own token, so a stopped one, or one asked again, cannot put its answer back. */
  const runs = new Map<number, object>();
  return {
    translations: {},

    translate: async (messageId, warned, to) => {
      const run = {};
      runs.set(messageId, run);
      const current = () => runs.get(messageId) === run;
      put(messageId, { busy: true, to, result: null, failed: null, original: false });
      try {
        const result = await get().runAi({ kind: "translate", messageId, to, warned, allowed: get().aiAllowed.includes(messageId) });
        if (!current()) return;
        if (result === null) return drop(messageId);
        put(messageId, { busy: false, to, result, failed: null, original: false });
      } catch (e) {
        if (current()) put(messageId, { busy: false, to, result: null, failed: errorText(e), original: false });
      }
    },

    stopTranslation: (messageId) => {
      runs.delete(messageId);
      drop(messageId);
    },

    showOriginal: (messageId, shown) => {
      const t = get().translations[messageId];
      if (t) put(messageId, { ...t, original: shown });
    },
  };
};
