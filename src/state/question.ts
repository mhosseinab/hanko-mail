// One question on its way to an answer, for Ask Hanko and the search box alike, and the parts a reply
// that looks facts up shares with it: the engine looks for the answer and tells each step, and waits before each request while the user reviews them.
import { backend, errorText } from "../backend";
import { tookText } from "../lib/ai";
import type { AiAnswer, AiEarlier, AiLive, AiReview, AiStep } from "../types";
import type { AppState } from "./types";

/** A question, or a reply, while it runs. Its token ends the request in the engine; once stopped, a late reply is dropped. */
export interface Run {
  token: string;
  stopped: boolean;
}

/** Where a question stands. */
export interface Progressing {
  busy: boolean;
  /** What was looked up so far, in order. */
  steps: AiStep[];
  /** What the model thinks and writes in the request under way; null once a step begins. */
  live: AiLive | null;
  result: AiAnswer | null;
  failed: string | null;
}

export const NOT_STARTED: Progressing = { busy: true, steps: [], live: null, result: null, failed: null };
const STOPPED = "Stopped.";

let runSeq = 0;
export const newRun = (): Run => ({ token: `ask-${Date.now()}-${++runSeq}`, stopped: false });

/** Ends a run: the request in the engine, and the review when it waits for the user. */
export function stopRun(get: () => AppState, run: Run): void {
  run.stopped = true;
  void backend.aiStop(run.token).catch(() => undefined);
  const review = get().sendPreview;
  if (review?.token === run.token) review.answer(null);
}

/** For comparing models: how long an answer took. */
export function tellTook(get: () => AppState, answer: AiAnswer): void {
  if (answer.tookMs != null && get().settings.ai_timing === "on") get().showToast(`The model answered in ${tookText(answer.tookMs)}.`);
}

/** What the requests under review are for. */
const QUESTION = { kind: "ask", scope: "Your question" } as const;
export const REPLY = { kind: "reply", scope: "Your reply" } as const;

/** Shows a request that waits. The user lets it go, lets all that follow go too, or ends the run. */
export async function review(get: () => AppState, run: Run, { number, host, instruction, text, hidden, scan }: AiReview, of: typeof QUESTION | typeof REPLY = QUESTION): Promise<void> {
  if (scan) {
    const choice = await get().showPreview({ host, instruction, text, hidden, scan, held: null, ...of }, run);
    if (!run.stopped) {
      await backend.aiScanDecide(run.token, number, choice === "approve").catch(() => stopRun(get, run));
    }
    return;
  }
  let rest = false;
  const allowRest = () => {
    rest = true;
    get().sendPreview?.answer(text);
  };
  const allowed = await get().showPreview({ host, instruction, text, hidden, held: null, ...of, allowRest }, run);
  if (run.stopped) return;
  if (allowed === null) stopRun(get, run);
  else await backend.aiAllow(run.token, rest ? undefined : number);
}

interface Asked {
  question: string;
  messageId: number | null;
  earlier: AiEarlier[];
  resume?: string;
  steps?: AiStep[];
  paused?: (reason: string) => void;
}

/** Takes a question to its answer, reporting each step. False when there is nothing to show: stopped, or cancelled in a review. */
export async function runQuestion(get: () => AppState, run: Run, asked: Asked, report: (patch: Partial<Progressing>) => void): Promise<boolean> {
  let steps = asked.steps ?? [];
  const hear = {
    step: (step: AiStep) => {
      if (run.stopped) return;
      steps = [...steps.filter((s) => s.n !== step.n), step].sort((a, b) => a.n - b.n);
      report({ steps, live: null });
    },
    live: (live: AiLive) => void (run.stopped || report({ live })),
    review: (asks: AiReview) => void review(get, run, asks),
  };
  try {
    const result = await backend.aiAsk(asked.question, asked.messageId, asked.earlier, run.token, hear, asked.resume, !!asked.paused);
    if (run.stopped) return false;
    tellTook(get, result);
    report({ busy: false, result });
  } catch (e) {
    if (e && typeof e === "object" && "resumable" in e && e.resumable === true && "message" in e && typeof e.message === "string") {
      if (!run.stopped && asked.paused) {
        asked.paused(e.message);
        return true;
      }
      // Only Ask Hanko chat can resume. Don't leave orphaned work in the engine.
      void backend.aiStop(run.token).catch(() => undefined);
      e = e.message;
    }
    const failed = errorText(e);
    if (run.stopped || failed === STOPPED) return false;
    report({ busy: false, failed });
  }
  return true;
}
