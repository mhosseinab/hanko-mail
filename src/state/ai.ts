// AI: requests with an optional preview, the request history, and questions asked of the mail.
import { backend, errorText } from "../backend";
import { tookText } from "../lib/ai";
import type { AiAnswer, AiPreview, AiRequestInput, AiSent, MessageSummary } from "../types";
import { NOT_STARTED, isLocal, newRun, runQuestion, stopRun, type Progressing, type Run } from "./question";
import type { Slice } from "./types";

export interface AiSlice {
  /** The text about to go to a model, shown until the user sends it or cancels. */
  /** A request waiting for the reader to review it: its text, what it is for and how much mail it holds. */
  sendPreview: (AiPreview & { kind: AiRequestInput["kind"]; scope: string; /** The question it belongs to, if any. */ token?: string; answer: (text: string | null) => void }) | null;
  /** A past request with the text that was sent, while it is being read. */
  sentShown: AiSent | null;
  /** Messages that carry a warning but which the user let the AI features work on, until the app is closed. */
  aiAllowed: number[];
  /** A question asked of the mailbox, with its answer once that has arrived. The list shows its sources. */
  answer: ({ question: string; busy: boolean; result: AiAnswer | null; failed?: string | null } & Partial<Pick<Progressing, "step" | "plan" | "found">>) | null;
  /** Asks a model, after showing the text when that is switched on. Null when the user cancelled, or `run` was stopped. */
  runAi: (request: AiRequestInput, run?: Run) => Promise<AiAnswer | null>;
  showSent: (requestId: number) => Promise<void>;
  closeSent: () => void;
  allowAi: (messageId: number) => void;
  /** Answers a question from the mail that matches it. */
  ask: (question: string) => Promise<void>;
  /** Back to an ordinary search for the same words. */
  closeAnswer: () => void;
  /** Ends the search box's question, if one is being answered. */
  stopAnswer: () => void;
}

export const selectAnswer = (s: AiSlice) => s.answer;
export const selectSendPreview = (s: AiSlice) => s.sendPreview;

/** The messages that answer the question: an answer's sources, or the ones a search alone found. Null while there is no answer. */
export function answeredBy(answer: AiSlice["answer"]): MessageSummary[] | null {
  // Newest first, as any search; the answer keeps its own numbering.
  if (answer?.result) return [...answer.result.sources].sort((x, y) => y.date - x.date);
  return answer && !answer.busy && answer.found && answer.plan && isLocal(answer.plan) ? answer.found.messages : null;
}

export const createAi: Slice<AiSlice> = (set, get) => {
  /** "3 messages": how much mail a request carries, for the review's first tag. */
  const scopeOf = (r: AiRequestInput): string => {
    if (r.kind === "summary" || r.kind === "reply") {
      const n = get().detail?.id === r.messageId ? Math.max(1, get().thread.length) : 1;
      return n === 1 ? "1 message" : `${n} messages`;
    }
    if (r.kind === "rewrite") return r.messageId === undefined ? "Your draft" : "Your draft and the conversation";
    if (r.kind === "draft") return "Your note";
    return "Your question";
  };
  /** The search box's question while it runs. */
  let asking: Run | null = null;
  return {
  sendPreview: null,
  sentShown: null,
  aiAllowed: [],
  answer: null,

  runAi: async (request, run) => {
    /** Sends the request, after showing its text first when the user wants that. */
    const send = async () => {
      if (get().settings.ai_preview !== "off") {
        const preview = await backend.aiPreview(request);
        if (run?.stopped) return null;
        // A held-back request has nothing to show; the engine lists it and says why.
        if (!preview.held) {
          let shown: AiSlice["sendPreview"] = null;
          const text = await new Promise<string | null>((answer) => set({ sendPreview: (shown = { ...preview, kind: request.kind, scope: scopeOf(request), token: run?.token, answer }) }));
          if (get().sendPreview === shown) set({ sendPreview: null });
          if (text === null || run?.stopped) return null;
          return backend.aiRun(request, text === preview.text ? undefined : text, run?.token);
        }
      }
      return backend.aiRun(request, undefined, run?.token);
    };
    const answer = await send();
    // For comparing models: how long this answer took.
    if (answer?.tookMs != null && get().settings.ai_timing === "on") get().showToast(`The model answered in ${tookText(answer.tookMs)}.`);
    return answer;
  },

  showSent: async (requestId) => {
    try {
      const sent = await backend.aiRequest(requestId);
      if (sent) set({ sentShown: sent });
      else get().showToast("That request is older than 30 days, so its text is no longer kept.");
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  closeSent: () => set({ sentShown: null }),
  allowAi: (messageId) => set({ aiAllowed: [...get().aiAllowed, messageId] }),

  ask: async (question) => {
    const asked = question.trim();
    if (!asked) return;
    get().stopAnswer();
    const run = (asking = newRun());
    // Another question, or a search, may replace this one while it is out.
    const current = () => asking === run && get().answer?.question === asked;
    get().closeMessage();
    set({ query: asked, answer: { ...NOT_STARTED, question: asked } });
    // The results come at once from this computer; the answer joins them when it is ready.
    void get().reloadList(false);
    const shown = await runQuestion(get, run, { question: asked, plan: null, earlier: [] }, (patch) => current() && set((s) => ({ answer: s.answer && { ...s.answer, ...patch } })));
    if (!current()) return;
    asking = null;
    if (!shown) return get().closeAnswer();
    if (!get().answer?.failed) await get().reloadList(false);
  },

  stopAnswer: () => {
    if (asking) stopRun(get, asking);
    asking = null;
  },

  closeAnswer: () => {
    get().stopAnswer();
    set({ answer: null });
    void get().reloadList(false);
  },
};
};
