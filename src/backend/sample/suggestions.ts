// Auto-Drafts in the sample backend: with the setting on and previews off, focused mail in the
// inbox from a person has a suggested reply waiting, as the engine would have written it.
import type { Backend } from "../index";
import { folders, messages } from "./data";
import { find, settings } from "./state";

type SuggestionsApi = Pick<Backend, "aiSuggestion" | "discardAiSuggestion" | "onSuggestionsProgress">;

const discarded = new Set<number>();
const own = () => new Set(messages.filter((m) => folders.find((f) => f.id === m.folderId)?.role === "sent").map((m) => m.fromAddress.toLowerCase()));

export const suggestions: SuggestionsApi = {
  aiSuggestion: async (id) => {
    const m = find(id);
    const mode = settings.get("ai_auto_drafts");
    if (!m || discarded.has(id) || (mode !== "focused" && mode !== "priority") || settings.get("ai_preview") !== "off") return null;
    if (folders.find((f) => f.id === m.folderId)?.role !== "inbox" || m.focused === false || own().has(m.fromAddress.toLowerCase())) return null;
    const first = m.fromName.split(" ")[0] || "there";
    return { html: `<p>Hi ${first},</p><p>Thanks, that works for me. I’ll get back to you with the details by Friday.</p>`, requestId: 0 };
  },
  discardAiSuggestion: async (id) => void discarded.add(id),
  onSuggestionsProgress: () => () => {},
};
