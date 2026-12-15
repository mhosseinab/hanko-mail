// The search: query, filters, and asking the server for more.
import { backend, errorText } from "../backend";
import type { SearchFilters } from "../types";
import { plural, type Slice } from "./types";

export const noFilters: SearchFilters = { accountId: null, hasAttachment: false, date: "any", after: null, before: null };

export interface SearchSlice {
  query: string;
  filters: SearchFilters;
  setQuery: (query: string) => void;
  setFilters: (patch: Partial<SearchFilters>) => void;
  searchServer: () => Promise<void>;
}

export const selectQuery = (s: SearchSlice) => s.query;
export const selectFilters = (s: SearchSlice) => s.filters;

export const createSearch: Slice<SearchSlice> = (set, get) => ({
  query: "",
  filters: noFilters,

  // The search box waits for a pause in typing before it calls this, so the search starts at once.
  setQuery: (query) => {
    const wasSearching = get().query.trim() !== "";
    // Other words are another search: the answer to the earlier question goes, and its request ends.
    const same = get().answer?.question === query.trim();
    if (!same) get().stopAnswer();
    set(same ? { query } : { query, answer: null });
    if (!query.trim()) {
      if (wasSearching) {
        get().clearDetail();
        set({ filters: noFilters, messageId: null, selected: [], items: [], pinned: [] });
        void get().reloadList(false);
      }
      return;
    }
    void get().reloadList(false);
  },

  setFilters: (change) => {
    set((s) => ({ filters: { ...s.filters, ...change } }));
    void get().reloadList(false);
  },

  searchServer: async () => {
    const { query, filters } = get();
    get().showToast("Searching the mail server…");
    try {
      const fetched = await backend.searchServer(query, filters.accountId);
      get().showToast(fetched === 0 ? "The server found nothing more." : `${plural(fetched, "more message")} downloaded from the server.`);
      await get().reloadList(false);
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
});
