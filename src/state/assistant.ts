// Ask Hanko and the conversation summary: AI reading mail for the
// reader, each answer with its sources. Stop ends the request; a reply that still comes is dropped.
import { backend, errorText } from "../backend";
import { EMPTY_PLAN, planQuery } from "../lib/query";
import { citations } from "../lib/question";
import type { AiAnswer, AiReadAll, SearchPlan } from "../types";
import { NOT_STARTED, isLocal, newRun, readsUnasked, runQuestion, stopRun, type Progressing, type Run } from "./question";
import { load } from "./cache";
import { composerReply } from "./quote";
import { noFilters } from "./search";
import type { Slice } from "./types";

/** A question asked in Ask Hanko. `busy` covers the steps to its first answer; `reading` the pass over every message. */
export interface Turn extends Progressing {
  id: number;
  question: string;
  /** The message whose conversation was asked about; null: all allowed mail. Stays when another message is opened. */
  messageId: number | null;
  /** The filters were changed, so the answer (if any) is for the older ones. */
  outdated: boolean;
  /** Every matching message is being read. The first answer stays until this is done. */
  reading: { read: number; total: number } | null;
  /** What reading every matching message would send, waiting for the user's confirmation. */
  readAll: AiReadAll | null;
  /** The answer is from every message that could be read, so any left out had nothing to read. */
  readEvery?: boolean;
}

interface SummaryState {
  busy: boolean;
  result: AiAnswer | null;
  failed: string | null;
}

export interface AssistantSlice {
  /** The questions asked in Ask Hanko and their answers, oldest first. */
  chat: Turn[];
  /** What a question is about: the open conversation (whenever a message is open), or all allowed mail. */
  askScope: "conversation" | "all";
  /** "all" holds while other messages are opened, until it is changed back or the chat is cleared. */
  setAskScope: (scope: "conversation" | "all") => void;
  askHanko: (question: string) => Promise<void>;
  /** Changes a question's filters and searches again, on this computer only. */
  editPlan: (turnId: number, patch: Partial<SearchPlan>) => Promise<void>;
  /** Answers a question again with its filters as they are now. */
  reask: (turnId: number) => Promise<void>;
  /** Ends what runs. An unanswered question goes; a pass over every message keeps what it has read. */
  stopHanko: () => void;
  clearChat: () => void;
  /** Opens a reply to the message asked about (or the first one cited), with the answer as the AI prompt's note. Sends nothing. */
  draftFromAnswer: (turnId: number) => Promise<void>;
  /** Puts a question's filters in the search box. */
  openAsSearch: (turnId: number) => void;
  /** Summaries by message, while open. */
  summaries: Record<number, SummaryState>;
  /** `warned`: the message carries a warning; the engine then holds the request back unless allowed. */
  summarize: (messageId: number, warned: boolean) => Promise<void>;
  stopSummary: (messageId: number) => void;
}

/** How many earlier questions go along, so "and from Theo?" is understood. */
const EARLIER = 4;
let turnSeq = 0;

export const selectTurn = (id: number) => (s: AssistantSlice) => s.chat.find((t) => t.id === id);

/** The chat with one turn changed; unchanged when that turn is gone. */
export const withTurn = (id: number, patch: Partial<Turn>) => (s: AssistantSlice) => ({ chat: s.chat.map((t) => (t.id === id ? { ...t, ...patch } : t)) });

export const createAssistant: Slice<AssistantSlice> = (set, get, api) => {
  /** The questions on their way. One asked again has an earlier state to go back to. */
  const runs = new Map<number, { run: Run; before?: Turn }>();
  let allChosen = false;
  const scope = () => (get().messageId === null || allChosen ? "all" : "conversation");
  api.subscribe((s, old) => {
    if (s.messageId !== old.messageId) set({ askScope: scope() });
  });

  /** Takes a turn out of its run: gone, or as it was before it was asked again. */
  const drop = (id: number) => {
    const before = runs.get(id)?.before;
    runs.delete(id);
    set((s) => ({ chat: before ? s.chat.map((t) => (t.id === id ? before : t)) : s.chat.filter((t) => t.id !== id) }));
  };
  const stopAsking = () => {
    for (const [id, { run }] of [...runs]) {
      stopRun(get, run);
      drop(id);
    }
  };
  const start = async (turn: Turn, before?: Turn) => {
    const run = newRun();
    const { id, question, plan } = turn;
    runs.set(id, { run, before });
    const current = () => runs.get(id)?.run === run;
    const earlier = plan?.earlier ?? get().chat.slice(0, get().chat.findIndex((t) => t.id === id)).slice(-EARLIER).map((t) => t.question);
    let all: AiReadAll | null = null;
    const shown = await runQuestion(get, run, { question, plan, earlier, readAll: (asked) => void (all = asked) }, (patch) => current() && set(withTurn(id, patch)));
    if (!current()) return;
    if (!shown) return drop(id);
    runs.delete(id);
    if (all) {
      set(withTurn(id, { busy: false, step: null, result: null, outdated: false, readAll: all }));
      if (readsUnasked(get().settings, all)) await get().confirmReadAll(id);
    } else if (!selectTurn(id)(get())?.failed) set(withTurn(id, { outdated: false, readEvery: false }));
  };

  return {
  chat: [],
  askScope: "all",
  summaries: {},

  setAskScope: (wanted) => {
    allChosen = wanted === "all" && get().messageId !== null;
    set({ askScope: scope() });
  },

  askHanko: async (question) => {
    const asked = question.trim();
    if (!asked) return;
    stopAsking();
    const { chat, askScope } = get();
    const messageId = askScope === "conversation" ? get().messageId : null;
    // About the open conversation there is nothing to plan: its own messages are read.
    const plan = messageId === null ? null : { ...EMPTY_PLAN, messageId, earlier: chat.slice(-EARLIER).map((t) => t.question) };
    const turn: Turn = { ...NOT_STARTED, id: ++turnSeq, question: asked, messageId, plan, outdated: false, reading: null, readAll: null };
    set({ chat: [...chat, turn] });
    await start(turn);
  },

  editPlan: async (id, patch) => {
    const turn = selectTurn(id)(get());
    if (!turn?.plan) return;
    // A request with the older filters must not go on; nothing is sent until the user asks again.
    const asking = runs.get(id);
    if (asking) stopRun(get, asking.run);
    runs.delete(id);
    get().dropReading(id);
    const plan = { ...turn.plan, ...patch, messageId: turn.plan.messageId, earlier: turn.plan.earlier };
    const local = isLocal(plan);
    set(withTurn(id, { plan, busy: false, step: null, failed: null, outdated: !local, ...(local ? { result: null } : {}) }));
    const current = () => selectTurn(id)(get())?.plan === plan; // not edited again since, nor cleared
    try {
      const found = await backend.aiSearch(turn.question, plan);
      if (current()) set(withTurn(id, { found }));
    } catch (e) {
      if (current()) set(withTurn(id, { failed: errorText(e) }));
    }
  },

  reask: async (id) => {
    const before = selectTurn(id)(get());
    if (!before || before.busy) return;
    stopAsking();
    get().dropReading(id);
    set(withTurn(id, { busy: true, failed: null }));
    await start(before, { ...before, reading: null, readAll: null });
  },

  stopHanko: () => {
    stopAsking();
    get().stopReading();
  },

  clearChat: () => {
    stopAsking();
    for (const t of get().chat) get().dropReading(t.id);
    allChosen = false;
    set({ chat: [], askScope: scope() });
  },

  draftFromAnswer: async (id) => {
    const turn = selectTurn(id)(get());
    const result = turn?.result;
    const cited = citations(result?.text ?? "").find((part) => typeof part === "number");
    const to = turn?.messageId ?? result?.sources[Number(cited ?? 1) - 1]?.id;
    if (!result?.text || to === undefined) return;
    try {
      const { detail } = await load(to);
      const own = get().accounts.find((a) => a.id === detail.accountId)?.address ?? "";
      get().compose(composerReply(detail, false, own));
      set({ aiNote: citations(result.text).filter((part) => typeof part === "string").join("").trim() });
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  openAsSearch: (id) => {
    const turn = selectTurn(id)(get());
    const plan = turn?.found?.plan ?? turn?.plan;
    if (!plan) return;
    const query = planQuery(plan);
    if (!query) return get().showToast("This question has no words or filters to search for.");
    get().closeMessage();
    set({ filters: noFilters });
    get().setQuery(query);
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
};
};
