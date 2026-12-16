// Auto-Drafts: when you open mail from a person (or only a priority sender), your model writes a
// suggested reply. It is the same request as Help me write's (masking, the never-send list,
// one-time codes and warnings hold), sent only while requests are not previewed, and kept for
// this session only: nothing goes to the server's Drafts unless you use it.
import { carriesWarning } from "../lib/distrust";
import { matchesSender, senderList } from "../lib/senders";
import { suggestionHtml } from "../lib/suggestion";
import type { MessageDetail } from "../types";
import type { Slice } from "./types";

export interface SuggestionsSlice {
  suggestions: Record<number, { state: "writing" } | { state: "ready"; text: string } | { state: "none" }>;
  /** Writes a suggestion for this message if the setting allows it and none was written yet. */
  suggestReply: (m: MessageDetail) => Promise<void>;
  /** Opens a reply with the suggestion as its text. */
  useSuggestion: (id: number) => void;
  discardSuggestion: (id: number) => void;
}

const NOTE = "Write a short reply that answers what the message asks, in my voice. If it asks nothing, acknowledge it in a sentence or two.";

export const createSuggestions: Slice<SuggestionsSlice> = (set, get) => ({
  suggestions: {},
  suggestReply: async (m) => {
    const mode = get().settings.ai_auto_drafts;
    if (!mode || mode === "off" || m.id in get().suggestions) return;
    if (!get().aiStatus) await get().loadAi();
    const s = get();
    if (s.settings.ai_consent !== "yes" || s.settings.ai_write === "off" || s.settings.ai_preview !== "off" || !s.aiStatus?.configured) return;
    const own = s.accounts.some((a) => a.address.toLowerCase() === m.fromAddress.toLowerCase());
    const priority = matchesSender(senderList(s.settings.priority_senders), m.fromAddress);
    const authServer = s.accounts.find((a) => a.id === m.accountId)?.authServer;
    if (own || m.focused === false || (mode === "priority" && !priority) || carriesWarning(m, authServer)) return;
    set((x) => ({ suggestions: { ...x.suggestions, [m.id]: { state: "writing" } } }));
    const signed = s.signatureDefaults.find((d) => d.accountId === m.accountId)?.replyId != null;
    const answer = await get().runAi({ kind: "reply", messageId: m.id, note: NOTE, warned: false, allowed: false, signed }).catch(() => null);
    const text = answer?.text?.trim();
    set((x) => ({ suggestions: { ...x.suggestions, [m.id]: text ? { state: "ready", text } : { state: "none" } } }));
  },
  useSuggestion: (id) => {
    const sug = get().suggestions[id];
    if (sug?.state !== "ready") return;
    get().openReply();
    const d = get().draft;
    if (d) get().touchDraft({ ...d, html: suggestionHtml(sug.text) + d.html });
    get().discardSuggestion(id);
  },
  discardSuggestion: (id) => set((x) => ({ suggestions: { ...x.suggestions, [id]: { state: "none" } } })),
});
