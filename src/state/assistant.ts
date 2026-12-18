// Ask Hanko and the conversation summary: AI reading mail for the
// reader, each answer with its sources. Stop ends the request; a reply that still comes is dropped.
import { backend, errorText } from "../backend";
import { citations } from "../lib/question";
import { aiOn } from "../lib/ai";
import type { AiAnswer, AiEarlier } from "../types";
import { NOT_STARTED, newRun, runQuestion, stopRun, type Progressing, type Run } from "./question";
import { load } from "./cache";
import { composerReply } from "./quote";
import type { Slice } from "./types";

/** A question asked in Ask Hanko. */
export interface Turn extends Progressing {
  id: number;
  question: string;
  /** The message whose conversation was asked about; null: all allowed mail. Stays when another message is opened. */
  messageId: number | null;
  startedAt?: number;
  /** An interrupted run must use the earlier questions and source ids it originally saw. */
  checkpoint?: { token: string; earlier: AiEarlier[] };
}

interface SummaryState {
  busy: boolean;
  result: AiAnswer | null;
  failed: string | null;
}

export interface AssistantSlice {
  /** The questions asked in Ask Hanko and their answers, oldest first. */
  chat: Turn[];
  lastAsked?: number;
  /** What a question is about: the open conversation (whenever a message is open), or all allowed mail. */
  askScope: "conversation" | "all";
  /** "all" holds while other messages are opened, until it is changed back or the chat is cleared. */
  setAskScope: (scope: "conversation" | "all") => void;
  askHanko: (question: string) => Promise<void>;
  /** Asks a question again. Its answer stays until there is a new one. */
  reask: (turnId: number) => Promise<void>;
  /** Continue interrupted work using the original question and scope. */
  resumeHanko: (turnId: number) => Promise<void>;
  restoreHanko: () => Promise<void>;
  discardHanko: (turnId: number) => Promise<void>;
  /** Asks it again from the messages its answer came from, when the model ran out of requests. */
  keepGoing: (turnId: number) => Promise<void>;
  /** Ends the question that runs. It goes, or back to the answer it had. */
  stopHanko: () => void;
  clearChat: () => void;
  /** Opens a reply to the message asked about (or the first one cited), with the answer as the AI prompt's note. Sends nothing. */
  draftFromAnswer: (turnId: number) => Promise<void>;
  /** Summaries by message, while open. */
  summaries: Record<number, SummaryState>;
  /** `warned`: the message carries a warning; the engine then holds the request back unless allowed. */
  summarize: (messageId: number, warned: boolean) => Promise<void>;
  stopSummary: (messageId: number) => void;
}

/** How many earlier questions go along, with the messages they were answered from, so "and from Theo?" is understood. */
const EARLIER = 4;
type Attempt = "restart" | "continue" | "resume";
let turnSeq = 0;

const selectTurn = (id: number) => (s: AssistantSlice) => s.chat.find((t) => t.id === id);
const discard = ({ checkpoint }: Pick<Turn, "checkpoint">) => checkpoint && backend.aiStop(checkpoint.token).catch(() => undefined);

/** The chat with one turn changed; unchanged when that turn is gone. */
const withTurn = (id: number, patch: Partial<Turn>) => (s: AssistantSlice) => ({ chat: s.chat.map((t) => (t.id === id ? { ...t, ...patch } : t)) });

export const createAssistant: Slice<AssistantSlice> = (set, get, api) => {
  /** The questions on their way. One asked again has an earlier state to go back to. */
  const runs = new Map<number, { run: Run; before?: Turn; checkpoint?: Turn["checkpoint"] }>();
  let allChosen = false;
  let cleared = 0;
  const notify = (text: string) => {
    if (!get().askOpen && aiOn(get().settings, "ask")) {
      get().showToast(text, { label: "Open Ask Hanko", run: () => set({ askOpen: true }) });
    }
  };
  // A sender group uses its first message's id for navigation, with no conversation open.
  const scope = () => (get().messageId === null || get().senderGroup !== null || allChosen ? "all" : "conversation");
  api.subscribe((s, old) => {
    if (s.messageId !== old.messageId || s.senderGroup !== old.senderGroup) set({ askScope: scope() });
  });

  /** Takes a turn out of its run: gone, or as it was before it was asked again. */
  const drop = (id: number) => {
    const active = runs.get(id);
    if (!active) return;
    void discard(active);
    const { before } = active;
    runs.delete(id);
    set((s) => ({ chat: before ? s.chat.map((t) => (t.id === id ? before : t)) : s.chat.filter((t) => t.id !== id) }));
  };
  const stopAsking = () => {
    for (const [id, { run }] of [...runs]) {
      stopRun(get, run);
      drop(id);
    }
  };
  const start = async (turn: Turn, attempt?: Attempt) => {
    const run = newRun();
    const { id, question, messageId } = turn;
    const saved = attempt === "resume" ? turn.checkpoint : undefined;
    // A resume can stop or fail before the engine moves the checkpoint to the new token.
    const before = turn.checkpoint ? { ...turn, checkpoint: undefined, steps: [] } : turn;
    runs.set(id, { run, checkpoint: saved, before: attempt && (before.result || before.failed) ? before : undefined });
    const current = () => runs.get(id)?.run === run;
    const { chat } = get();
    const end = chat.findIndex((t) => t.id === id) + Number(attempt === "continue");
    const earlier = turn.checkpoint?.earlier ?? chat.slice(0, end).filter(t => !t.checkpoint).slice(-EARLIER).map((t) => ({ question: t.question, sources: t.result?.sources.map((m) => m.id) ?? [] }));
    const report = (patch: Partial<Turn>) => { if (current()) set(withTurn(id, patch)); };
    const paused = (failed: string) => report({ busy: false, live: null, failed, checkpoint: { token: run.token, earlier } });
    const shown = await runQuestion(get, run, { question, messageId, earlier, paused, resume: saved?.token, steps: saved && turn.steps }, report);
    if (!current()) return;
    if (!shown) return drop(id);
    runs.delete(id);
    const completed = selectTurn(id)(get());
    notify(completed?.checkpoint ? "Ask Hanko paused." : completed?.failed ? "Ask Hanko couldn’t finish." : "Your answer is ready.");
    if (saved && completed && completed.failed !== null && !completed.checkpoint) await discard(turn);
  };
  const again = async (id: number, attempt: Attempt) => {
    const before = selectTurn(id)(get());
    if (!before || runs.size || before.busy || (attempt === "resume" && !before.checkpoint)) return;
    if (attempt !== "resume") void discard(before);
    const begin = withTurn(id, { busy: true, startedAt: performance.now(), steps: attempt === "resume" ? before.steps : [], live: null, failed: null, checkpoint: undefined });
    set(s => ({ ...begin(s), lastAsked: id }));
    await start(before, attempt);
  };

  return {
  chat: [],
  askScope: "all",
  summaries: {},

  restoreHanko: async () => {
    const generation = cleared;
    try {
      const saved = await backend.aiPaused();
      const seen = new Set(get().chat.map(t => t.checkpoint?.token));
      const turns: Turn[] = [];
      for (const { token, earlier, question, messageId, step } of saved) {
        if (generation !== cleared) {
          await backend.aiStop(token);
        } else if (!seen.has(token)) {
          seen.add(token);
          turns.push({ ...NOT_STARTED, id: ++turnSeq, question, messageId, busy: false, checkpoint: { token, earlier }, steps: step.n ? [step] : [] });
        }
      }
      if (turns.length) {
        set(s => ({ chat: [...turns, ...s.chat] }));
        notify(turns.length === 1 ? "You can resume a saved question." : `You can resume ${turns.length} saved questions.`);
      }
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  discardHanko: async (id) => {
    const turn = selectTurn(id)(get());
    if (!turn?.checkpoint) return;
    try {
      await backend.aiStop(turn.checkpoint.token);
      set(s => ({ chat: s.chat.filter(t => t.checkpoint !== turn.checkpoint) }));
    } catch (e) {
      get().showToast(errorText(e));
    }
  },

  setAskScope: (wanted) => {
    allChosen = wanted === "all" && get().messageId !== null;
    set({ askScope: scope() });
  },

  askHanko: async (question) => {
    const asked = question.trim();
    if (!asked) return;
    stopAsking();
    const { chat, askScope } = get();
    const turn: Turn = { ...NOT_STARTED, startedAt: performance.now(), id: ++turnSeq, question: asked, messageId: askScope === "conversation" ? get().messageId : null };
    set({ chat: [...chat, turn], lastAsked: turn.id });
    await start(turn);
  },

  reask: (id) => again(id, "restart"),
  resumeHanko: (id) => again(id, "resume"),
  keepGoing: (id) => again(id, "continue"),

  stopHanko: stopAsking,

  clearChat: () => {
    cleared++;
    stopAsking();
    get().chat.forEach(discard);
    allChosen = false;
    set({ chat: [], askScope: scope(), lastAsked: undefined });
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
