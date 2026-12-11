// Ask Hanko (D02) and the conversation summary (D01 7:478, D02 7:877): AI reading mail for the
// reader, each answer with its sources. Stop stops waiting: the reply, if it comes, is dropped.
import { backend, errorText } from "../backend";
import type { AiAnswer } from "../types";
import type { Slice } from "./types";

interface Turn {
  question: string;
  busy: boolean;
  result: AiAnswer | null;
  failed: string | null;
}

interface SummaryState {
  busy: boolean;
  result: AiAnswer | null;
  failed: string | null;
}

export interface AssistantSlice {
  /** The questions asked in Ask Hanko and their answers, oldest first. */
  chat: Turn[];
  askHanko: (question: string) => Promise<void>;
  stopHanko: () => void;
  clearChat: () => void;
  /** Summaries by message, while open. */
  summaries: Record<number, SummaryState>;
  /** `warned`: the message carries a warning; the engine then holds the request back unless allowed. */
  summarize: (messageId: number, warned: boolean) => Promise<void>;
  stopSummary: (messageId: number) => void;
}

let turnSeq = 0;
const SKIP = new Set(["re", "fw", "fwd", "the", "and", "for", "with", "from", "this", "that"]);

export const createAssistant: Slice<AssistantSlice> = (set, get) => ({
  chat: [],
  summaries: {},

  askHanko: async (question) => {
    const asked = question.trim();
    if (!asked) return;
    const seq = ++turnSeq;
    set((s) => ({ chat: [...s.chat, { question: asked, busy: true, result: null, failed: null }] }));
    const done = (patch: Partial<Turn>) => {
      if (seq !== turnSeq) return; // stopped, or another question since
      set((s) => ({ chat: s.chat.map((t, i) => (i === s.chat.length - 1 ? { ...t, busy: false, ...patch } : t)) }));
    };
    try {
      // About the open conversation: its subject's words lead the search, so its messages are found.
      const m = get().detail;
      const plan = m
        ? { words: m.subject.toLowerCase().split(/\W+/).filter((w) => w.length > 2 && !SKIP.has(w)), from: "", after: "", before: "" }
        : await backend.aiPlan(asked);
      const result = await get().runAi({ kind: "ask", question: asked, plan });
      // Cancelled in the review: the question goes as if it had not been asked.
      if (result === null) {
        if (seq === turnSeq) set((s) => ({ chat: s.chat.slice(0, -1) }));
        return;
      }
      done({ result });
    } catch (e) {
      done({ failed: errorText(e) });
    }
  },

  stopHanko: () => {
    turnSeq++;
    set((s) => ({ chat: s.chat.filter((t) => !t.busy) }));
  },

  clearChat: () => {
    turnSeq++;
    set({ chat: [] });
  },

  summarize: async (messageId, warned) => {
    const put = (v: SummaryState) => set((s) => ({ summaries: { ...s.summaries, [messageId]: v } }));
    put({ busy: true, result: null, failed: null });
    try {
      const result = await get().runAi({ kind: "summary", messageId, warned, allowed: get().aiAllowed.includes(messageId) });
      if (!get().summaries[messageId]?.busy) return; // stopped
      if (result === null) return set((s) => ({ summaries: Object.fromEntries(Object.entries(s.summaries).filter(([k]) => Number(k) !== messageId)) }));
      put({ busy: false, result, failed: null });
    } catch (e) {
      if (get().summaries[messageId]?.busy) put({ busy: false, result: null, failed: errorText(e) });
    }
  },

  stopSummary: (messageId) => set((s) => ({ summaries: Object.fromEntries(Object.entries(s.summaries).filter(([k]) => Number(k) !== messageId)) })),
});
