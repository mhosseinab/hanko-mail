// Preferences as stored, the desktop's font and the update found by the daily check.
import { backend, errorText } from "../backend";
import type { UpdateAvailable } from "../backend";
import { useTwelveHourClock } from "../lib/dates";
import { senderList, toggleSender } from "../lib/senders";
import type { Rule, SavedSignature, SignatureDefaults } from "../types";
import type { Slice } from "./types";

const KEYS = ["theme", "density", "body_days", "files_older", "files_older_from", "files_older_to", "notifications", "undo_seconds", "google_client_id", "google_client_secret", "microsoft_client_id", "block_trackers", "phishing_warnings", "brand_logos", "close_to_tray", "start_at_login", "focused_inbox", "image_senders", "remote_images", "blocked_senders", "font", "text_size", "time_format", "onboarded", "update_check", "thread_collapsed", "seen_version", "ai_consent", "ai_memory", "ai_server", "ai_model", "ai_providers", "ai_provider", "ai_summaries", "ai_write", "ai_write_open", "ai_ask", "ai_files", "ai_look_up", "ai_preview", "ai_timing", "ai_thinking", "ai_never_send", "list_density", "reading_pane", "pinned_top", "conversations", "mark_read", "notify_for", "priority_senders", "group_by_sender", "screen_new_senders", "ai_auto_drafts", "send_to_places", "kind_views", "other_kinds", "closed_kinds", "today_plan"];

export interface SettingsSlice {
  /** User preferences, as stored (all strings). */
  settings: Record<string, string>;
  /** The desktop's own font, read once at start. */
  systemFont: { family: string; light: boolean };
  /** A newer version of HankoMail, when the daily check found one. */
  update: UpdateAvailable | null;
  loadPreferences: () => Promise<void>;
  /** Resolves with whether it was stored; if not, the old value is back and a toast says why. Refuses what needs the user's agreement first: see `askReadFiles`. */
  setSetting: (key: string, value: string) => Promise<boolean>;
  /** Puts a sender on the priority list, or takes them off it. */
  togglePriority: (address: string) => Promise<boolean>;
  /** Which signature an account uses for new mail and for replies. */
  setSignatureDefaults: (d: SignatureDefaults) => Promise<void>;
  /** Save a signature (id 0 makes a new one). Resolves with its id, or null when the engine refused. */
  saveSignature: (s: SavedSignature) => Promise<number | null>;
  deleteSignature: (id: number) => Promise<void>;
  /** The rules that file mail as it arrives, in order. */
  rules: Rule[];
  loadRules: () => Promise<void>;
  /** Save a rule (id 0 makes a new one). Resolves with its id, or null when the engine refused. */
  saveRule: (rule: Rule) => Promise<number | null>;
  deleteRule: (id: number) => Promise<void>;
}

export const selectSettings = (s: SettingsSlice) => s.settings;
export const selectSetting = (key: string) => (s: SettingsSlice) => s.settings[key];

export const createSettings: Slice<SettingsSlice> = (set, get) => ({
  settings: {},
  systemFont: { family: "", light: false },
  update: null,

  loadPreferences: async () => {
    const [signatures, signatureDefaults, values] = await Promise.all([backend.listSignatures(), backend.signatureDefaults(), Promise.all(KEYS.map((k) => backend.getSetting(k)))]);
    const settings: Record<string, string> = {};
    KEYS.forEach((k, i) => {
      if (values[i] !== null) settings[k] = values[i];
    });
    const split = get().settings.focused_inbox !== settings.focused_inbox;
    useTwelveHourClock(settings.time_format === "12");
    set({ signatures, signatureDefaults, settings });
    void get().loadTemplates();
    void get().loadDeadlines();
    if (split) await get().reloadList(false); // the first list was loaded before the preference was known
  },

  rules: [],
  loadRules: async () => set({ rules: await backend.listRules() }),
  saveRule: async (rule) => {
    try {
      const id = await backend.saveRule(rule);
      await get().loadRules();
      return id;
    } catch (e) {
      get().showToast(errorText(e));
      return null;
    }
  },
  deleteRule: async (id) => {
    set((s) => ({ rules: s.rules.filter((r) => r.id !== id) }));
    await backend.deleteRule(id).catch((e) => get().showToast(errorText(e)));
  },
  saveSignature: async (sig) => {
    try {
      const id = await backend.saveSignature(sig);
      set((s) => ({ signatures: [...s.signatures.filter((x) => x.id !== id), { ...sig, id }].sort((a, b) => a.name.localeCompare(b.name)) }));
      return id;
    } catch (e) {
      get().showToast(errorText(e));
      return null;
    }
  },
  deleteSignature: async (id) => {
    set((s) => ({ signatures: s.signatures.filter((x) => x.id !== id), signatureDefaults: s.signatureDefaults.map((d) => ({ ...d, newId: d.newId === id ? null : d.newId, replyId: d.replyId === id ? null : d.replyId })) }));
    await backend.deleteSignature(id).catch((e) => get().showToast(errorText(e)));
  },
  setSignatureDefaults: async (d) => {
    set((s) => ({ signatureDefaults: [...s.signatureDefaults.filter((x) => x.accountId !== d.accountId), d] }));
    await backend.setSignatureDefaults(d);
  },
  togglePriority: (address) => get().setSetting("priority_senders", JSON.stringify(toggleSender(senderList(get().settings.priority_senders), address))),
  setSetting: async (key, value) => {
    if (key === "ai_files") throw new Error(`${key} is changed only after the user was asked.`);
    const { [key]: before } = get().settings;
    set((s) => ({ settings: { ...s.settings, [key]: value } }));
    try {
      await backend.setSetting(key, value);
    } catch (e) {
      set((s) => {
        if (s.settings[key] !== value) return {}; // changed again meanwhile
        const { [key]: _, ...rest } = s.settings;
        return { settings: before === undefined ? rest : { ...rest, [key]: before } };
      });
      get().showToast(errorText(e));
      return false;
    }
    if (key === "time_format") useTwelveHourClock(value === "12");
    // These change what the list shows: read it again so every row is redrawn. Priority senders' mail is always Focused.
    if (key === "focused_inbox" || key === "time_format" || key === "priority_senders") await get().reloadList(true);
    return true;
  },
});
