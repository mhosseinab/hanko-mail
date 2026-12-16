// Saved AI providers: add, edit, switch and remove, each keeping its own key in the keychain.
import { backend, errorText } from "../backend";
import { activeProvider, hostName, newProviderId, providers, type AiProvider } from "../lib/aiProviders";
import type { Slice } from "./types";

export interface AiProvidersSlice {
  /** Which saved providers that are not in use have a key. */
  aiProviderKeys: Record<string, boolean>;
  loadAiProviderKeys: () => Promise<void>;
  /** Saves a provider (id "" adds one). A key typed goes only with that provider. */
  saveAiProvider: (p: AiProvider, key: string) => Promise<string | null>;
  /** Puts this provider in use: its server, model, thinking and key. */
  switchAiProvider: (id: string) => Promise<void>;
  /** Removes a provider that is not in use, and its key. */
  removeAiProvider: (id: string) => Promise<void>;
}

export const createAiProviders: Slice<AiProvidersSlice> = (set, get) => {
  const store = (list: AiProvider[]) => get().setSetting("ai_providers", JSON.stringify(list));
  const fail = (e: unknown) => (get().showToast(errorText(e)), false);
  return {
    aiProviderKeys: {},
    loadAiProviderKeys: async () => {
      const active = activeProvider(get().settings);
      const others = providers(get().settings).filter((p) => p.id !== active);
      const has = await Promise.all(others.map((p) => backend.aiProviderHasKey(p.id).catch(() => false)));
      set({ aiProviderKeys: Object.fromEntries(others.map((p, i) => [p.id, has[i]])) });
    },
    saveAiProvider: async (p, key) => {
      const s = get().settings;
      const list = providers(s);
      const active = activeProvider(s);
      const id = p.id || newProviderId(list);
      const next = { ...p, id, name: p.name.trim() || hostName(p.server.trim()), server: p.server.trim(), model: p.model.trim() };
      if (!(await store(list.some((x) => x.id === id) ? list.map((x) => (x.id === id ? next : x)) : [...list, next]))) return null;
      const live = id === active || !active;
      if (live) {
        for (const [k, v] of [["ai_provider", id], ["ai_server", next.server], ["ai_model", next.model], ["ai_thinking", next.thinking]]) if (!(await get().setSetting(k, v))) return null;
        if (key && !(await backend.aiSetKey(key).then(() => true, fail))) return null;
      } else if (key && !(await backend.aiSetProviderKey(id, key).then(() => true, fail))) return null;
      await Promise.all([get().loadAi(), get().loadAiProviderKeys()]);
      return id;
    },
    switchAiProvider: async (id) => {
      const s = get().settings;
      const list = providers(s);
      const from = activeProvider(s);
      const to = list.find((p) => p.id === id);
      if (!to || id === from) return;
      // The stored copy of the one in use is brought up to date first, so nothing is lost.
      if (!(await store(list)) || !(await backend.aiSwitchKey(from, id).then(() => true, fail))) return;
      for (const [k, v] of [["ai_provider", id], ["ai_server", to.server], ["ai_model", to.model], ["ai_thinking", to.thinking]]) await get().setSetting(k, v);
      set({ aiTested: null });
      await Promise.all([get().loadAi(), get().loadAiProviderKeys()]);
      get().showToast(`Now using ${to.name}.`);
    },
    removeAiProvider: async (id) => {
      const s = get().settings;
      if (id === activeProvider(s)) return;
      if (!(await backend.aiSetProviderKey(id, "").then(() => true, fail))) return;
      await store(providers(s).filter((p) => p.id !== id));
      await get().loadAiProviderKeys();
    },
  };
};
