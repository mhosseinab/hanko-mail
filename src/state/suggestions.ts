// Auto-Drafts: the reply the engine suggested for new mail in the background, while Settings,
// AI & privacy asks for one. It is the same request as Help me write's (masking, the never-send
// list, one-time codes and warnings hold), and it is kept on this computer only: nothing goes
// to the server's Drafts unless you use it.
import { backend } from "../backend";
import type { AiSuggestion, SuggestionsProgress } from "../backend/generated";
import type { Slice } from "./types";

export interface SuggestionsSlice {
  /** By message: the suggestion, or null when there is none. */
  suggestions: Record<number, AiSuggestion | null>;
  suggestionsProgress: SuggestionsProgress | null;
  loadSuggestion: (id: number) => Promise<void>;
  /** Opens a reply with the suggestion as its text; `keep` leaves the suggestion for later. */
  useSuggestion: (id: number, keep?: boolean) => void;
  discardSuggestion: (id: number) => Promise<void>;
  setSuggestionsProgress: (p: SuggestionsProgress) => void;
}

export const createSuggestions: Slice<SuggestionsSlice> = (set, get) => ({
  suggestions: {},
  suggestionsProgress: null,
  loadSuggestion: async (id) => {
    const found = await backend.aiSuggestion(id).catch(() => null);
    set((x) => ({ suggestions: { ...x.suggestions, [id]: found } }));
  },
  useSuggestion: (id, keep = false) => {
    const sug = get().suggestions[id];
    if (!sug) return;
    get().openReply();
    const d = get().draft;
    if (d) get().touchDraft({ ...d, html: sug.html + d.html });
    if (!keep) void get().discardSuggestion(id);
  },
  discardSuggestion: async (id) => {
    set((x) => ({ suggestions: { ...x.suggestions, [id]: null } }));
    await backend.discardAiSuggestion(id).catch(() => undefined);
  },
  setSuggestionsProgress: (p) => {
    set({ suggestionsProgress: p.total ? p : null });
    const open = get().detail?.id;
    if (open != null) void get().loadSuggestion(open);
  },
});
