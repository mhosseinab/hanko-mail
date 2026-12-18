// AI: requests with an optional preview, the request history, and questions asked of the mail.
import { backend, errorText } from "../backend";
import type { AiAnswer, AiPreview, AiReview, AiRequestInput, AiSent, MessageSummary } from "../types";
import { NOT_STARTED, REPLY, newRun, review, runQuestion, stopRun, tellTook, type Progressing, type Run } from "./question";
import type { Slice } from "./types";

/** A request under review. One with `allowRest` follows others of the same question or reply, which can go on without further reviews. */
type Review = AiPreview & { scan?: AiReview["scan"]; kind: AiRequestInput["kind"] | "ask"; scope: string; token?: string; allowRest?: () => void; answer: (text: string | null) => void };

export interface AiSlice {
  /** A request waiting for the user to review it: its text, what it is for and how much mail it holds. */
  sendPreview: Review | null;
  /** A past request with the text that was sent, while it is being read. */
  sentShown: AiSent | null;
  /** Messages that carry a warning but which the user let the AI features work on, until the app is closed. */
  aiAllowed: number[];
  /** A question asked of the mailbox, with its answer once that has arrived. The list shows its sources. */
  answer: ({ question: string } & Progressing) | null;
  /** Shows a request, after any other under review, and returns its text as the user lets it go. Null: cancelled, or its question was stopped. */
  showPreview: (preview: Omit<Review, "token" | "answer">, run?: Run) => Promise<string | null>;
  /** Asks a model, after showing the text when that is switched on. Null when the user cancelled, or stopped the run.
   *  `looking` is told when a reply starts to look facts up; each of its further requests is shown too. */
  runAi: (request: AiRequestInput, run?: Run, looking?: () => void) => Promise<AiAnswer | null>;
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

/** The messages an answer is drawn from, newest first as in any search; the answer keeps its own numbering. Null while there is none. */
export const answeredBy = (answer: AiSlice["answer"]): MessageSummary[] | null => (answer?.result ? [...answer.result.sources].sort((x, y) => y.date - x.date) : null);

export const createAi: Slice<AiSlice> = (set, get) => {
  /** "3 messages": how much mail a request carries, for the review's first tag. */
  const scopeOf = (r: AiRequestInput): string => {
    if (r.kind === "summary" || r.kind === "reply") {
      const n = get().detail?.id === r.messageId ? Math.max(1, get().thread.length) : 1;
      return n === 1 ? "1 message" : `${n} messages`;
    }
    if (r.kind === "translate") return "1 message";
    if (r.kind === "rewrite") return r.messageId === undefined ? "Your draft" : "Your draft and the conversation";
    return "Your note";
  };
  /** The search box's question while it runs. */
  let asking: Run | null = null;
  /** The last review that was shown or waits for its turn. */
  let reviews: Promise<unknown> = Promise.resolve();
  return {
  sendPreview: null,
  sentShown: null,
  aiAllowed: [],
  answer: null,

  showPreview: (preview, run) => {
    const review = reviews.then(async () => {
      if (run?.stopped) return null;
      const text = await new Promise<string | null>((answer) => set({ sendPreview: { ...preview, token: run?.token, answer } }));
      set({ sendPreview: null });
      return text;
    });
    reviews = review;
    return review;
  },

  runAi: async (request, run, looking) => {
    let edited: string | undefined;
    if (get().settings.ai_preview !== "off") {
      const preview = await backend.aiPreview(request);
      // A held-back request has nothing to show; the engine lists it and says why.
      if (!preview.held) {
        const text = await get().showPreview({ ...preview, kind: request.kind, scope: scopeOf(request) }, run);
        if (text === null) return null;
        if (text !== preview.text) edited = text;
      }
    }
    try {
      const answer = await backend.aiRun(request, edited, run?.token, run && { step: () => looking?.(), review: (asks) => void review(get, run, asks, REPLY) });
      if (run?.stopped) return null;
      tellTook(get, answer);
      return answer;
    } catch (e) {
      if (run?.stopped) return null;
      throw e;
    }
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
    const shown = await runQuestion(get, run, { question: asked, messageId: null, earlier: [] }, (patch) => current() && set((s) => ({ answer: s.answer && { ...s.answer, ...patch } })));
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
