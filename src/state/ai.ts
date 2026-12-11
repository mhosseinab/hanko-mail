// AI: requests with an optional preview, the request history, and questions asked of the mail.
import { backend, errorText } from "../backend";
import { tookText } from "../lib/ai";
import type { AiAnswer, AiPreview, AiRequestInput, AiSent } from "../types";
import type { Slice } from "./types";

export interface AiSlice {
  /** The text about to go to a model, shown until the user sends it or cancels. */
  /** A request waiting for the reader to review it (D11): its text, what it is for and how much mail it holds. */
  sendPreview: (AiPreview & { kind: AiRequestInput["kind"]; scope: string; answer: (text: string | null) => void }) | null;
  /** A past request with the text that was sent, while it is being read. */
  sentShown: AiSent | null;
  /** Messages that carry a warning but which the user let the AI features work on, until the app is closed. */
  aiAllowed: number[];
  /** A question asked of the mailbox, with its answer once that has arrived. The list shows its sources. */
  answer: { question: string; busy: boolean; result: AiAnswer | null; failed?: string } | null;
  /** Asks a model, after showing the text when that is switched on. Null when the user cancelled. */
  runAi: (request: AiRequestInput) => Promise<AiAnswer | null>;
  showSent: (requestId: number) => Promise<void>;
  closeSent: () => void;
  allowAi: (messageId: number) => void;
  /** Answers a question from the mail that matches it. */
  ask: (question: string) => Promise<void>;
  /** Back to an ordinary search for the same words. */
  closeAnswer: () => void;
}

export const selectAnswer = (s: AiSlice) => s.answer;
export const selectSendPreview = (s: AiSlice) => s.sendPreview;

export const createAi: Slice<AiSlice> = (set, get) => {
  /** "3 messages": how much mail a request carries, for the review's first tag (14:1906). */
  const scopeOf = (r: AiRequestInput): string => {
    if (r.kind === "summary" || r.kind === "reply") {
      const n = get().detail?.id === r.messageId ? Math.max(1, get().thread.length) : 1;
      return n === 1 ? "1 message" : `${n} messages`;
    }
    if (r.kind === "rewrite") return r.messageId === undefined ? "Your draft" : "Your draft and the conversation";
    if (r.kind === "draft") return "Your note";
    return "Your question";
  };
  return {
  sendPreview: null,
  sentShown: null,
  aiAllowed: [],
  answer: null,

  runAi: async (request) => {
    /** Sends the request, after showing its text first when the user wants that. */
    const send = async () => {
      if (get().settings.ai_preview !== "off") {
        const preview = await backend.aiPreview(request);
        // A held-back request has nothing to show; the engine lists it and says why.
        if (!preview.held) {
          const text = await new Promise<string | null>((answer) => set({ sendPreview: { ...preview, kind: request.kind, scope: scopeOf(request), answer } }));
          set({ sendPreview: null });
          if (text === null) return null;
          return backend.aiRun(request, text === preview.text ? undefined : text);
        }
      }
      return backend.aiRun(request);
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
    get().closeMessage();
    set({ query: asked, answer: { question: asked, busy: true, result: null } });
    // The results come at once from this computer; the answer joins them when it is ready.
    void get().reloadList(false);
    let result: AiAnswer | null = null;
    try {
      // First the question alone, so the model can say what to search for; then the search, here.
      const plan = await backend.aiPlan(asked);
      if (get().answer?.question !== asked) return;
      result = await get().runAi({ kind: "ask", question: asked, plan });
    } catch (e) {
      if (get().answer?.question === asked) set({ answer: { question: asked, busy: false, result: null, failed: errorText(e) } });
      return;
    }
    // Another question, or a search, may have replaced this one while it was out.
    if (get().answer?.question !== asked) return;
    if (!result) return get().closeAnswer();
    set({ answer: { question: asked, busy: false, result } });
    await get().reloadList(false);
  },

  closeAnswer: () => {
    set({ answer: null });
    void get().reloadList(false);
  },
};
};
