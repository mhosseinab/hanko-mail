// Templates: reusable messages the composer inserts, the check before sending that no fill-in
// was left as it is, and the follow-up reminder that goes with a message as it is sent.
import { backend, errorText } from "../backend";
import { fillsLeft } from "../lib/fills";
import type { SavedTemplate } from "../types";
import type { AppState, Slice } from "./types";

export interface TemplatesSlice {
  templates: SavedTemplate[];
  loadTemplates: () => Promise<void>;
  /** Save a template (id 0 makes a new one). Resolves with its id, or null when it was refused. */
  saveTemplate: (t: SavedTemplate) => Promise<number | null>;
  deleteTemplate: (id: number) => Promise<void>;
  /** Set while the open message still has fill-ins: what Send was asked to do. */
  fillWarning: { sendAt?: number } | null;
  /** Send the open message, or first ask about the fill-ins it still has. */
  sendChecked: (sendAt?: number) => Promise<void>;
  /** Answer the fill-in question: send anyway, or go back to the text. */
  answerFillWarning: (send: boolean) => Promise<void>;
}

/** Send the open message; a "remind me if no reply" set on it is stored with it (sendOpen). */
const sendWithReminder = (get: () => AppState, sendAt?: number) => get().sendOpen(sendAt);

const byName = (list: SavedTemplate[]) => [...list].sort((a, b) => a.name.localeCompare(b.name));

export const createTemplates: Slice<TemplatesSlice> = (set, get) => ({
  templates: [],
  loadTemplates: async () => set({ templates: byName(await backend.listTemplates()) }),
  saveTemplate: async (t) => {
    try {
      const id = await backend.saveTemplate(t);
      // The engine cleans what it keeps (name, subject, html): show what it kept.
      await get().loadTemplates();
      return id;
    } catch (e) {
      get().showToast(errorText(e));
      return null;
    }
  },
  deleteTemplate: async (id) => {
    try {
      await backend.deleteTemplate(id);
    } catch (e) {
      get().showToast(errorText(e));
    }
    await get().loadTemplates();
  },
  fillWarning: null,
  sendChecked: async (sendAt) => {
    const d = get().draft;
    if (d && fillsLeft(d.html) > 0) return set({ fillWarning: { sendAt } });
    await sendWithReminder(get, sendAt);
  },
  answerFillWarning: async (send) => {
    const w = get().fillWarning;
    set({ fillWarning: null });
    if (send && w) await sendWithReminder(get, w.sendAt);
  },
});
