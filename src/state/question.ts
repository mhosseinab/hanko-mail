// One question on its way to an answer, for Ask Hanko and the search box alike: the model plans the
// search, this computer searches, and the model words the answer from what was found.
import { backend, errorText } from "../backend";
import type { AiAnswer, AiFound, AiReadAll, SearchPlan } from "../types";
import type { AppState } from "./types";

/** A question while it runs. Its token ends the request in the engine; once stopped, a late reply is dropped. */
export interface Run {
  token: string;
  stopped: boolean;
}

/** Where a question stands. */
export interface Progressing {
  /** True while the question is worked on; `step` then says what is being done. */
  busy: boolean;
  step: "planning" | "searching" | "answering" | null;
  plan: SearchPlan | null;
  found: AiFound | null;
  result: AiAnswer | null;
  failed: string | null;
}

export const NOT_STARTED: Progressing = { busy: true, step: null, plan: null, found: null, result: null, failed: null };
const STOPPED = "Stopped.";

let runSeq = 0;
export const newRun = (): Run => ({ token: `ask-${Date.now()}-${++runSeq}`, stopped: false });

/** A search this computer answers by itself: the messages are the answer, and no model reads them. */
export const isLocal = (plan: SearchPlan) => plan.operation === "list" || plan.operation === "count" || plan.operation === "latest";

/** How many messages go in one request, as in the engine. */
const ONE_REQUEST = 6;
/** More matches than this are read only after a yes. */
const MOST_UNASKED = 100;
type Settings = AppState["settings"];
const reviewed = (settings: Settings) => settings.ai_preview !== "off";
/** True when these may be read without asking: no request is reviewed, and reading more was not switched off. */
export const readsUnasked = (settings: Settings, all: AiReadAll) => !reviewed(settings) && settings.ai_read_more !== "off" && all.ids.length <= MOST_UNASKED;

/** What reading every match would send, for a sum, which is wrong without all of them. Null when one request does, or reading more is off. */
async function everyMatch(settings: Settings, question: string, plan: SearchPlan, found: AiFound): Promise<AiReadAll | null> {
  if (plan.operation !== "extract" || found.total <= ONE_REQUEST || (!reviewed(settings) && settings.ai_read_more === "off")) return null;
  const all = await backend.aiReadAllPreview(question, plan);
  return all.ids.length > ONE_REQUEST ? all : null;
}

/** Ends a run: the request in the engine, and the review when it waits for the user. */
export function stopRun(get: () => AppState, run: Run): void {
  run.stopped = true;
  void backend.aiStop(run.token).catch(() => undefined);
  const review = get().sendPreview;
  if (review?.token === run.token) review.answer(null);
}

/**
 * Takes a question from its plan (made by the model when null) to its answer, reporting each step.
 * False when there is nothing to show: stopped, or cancelled in the review. With `readAll`, an answer
 * that needs more than one request is left to it.
 */
export async function runQuestion(get: () => AppState, run: Run, asked: { question: string; plan: SearchPlan | null; earlier: string[]; readAll?: (all: AiReadAll) => void }, report: (patch: Partial<Progressing>) => void): Promise<boolean> {
  const { question, earlier } = asked;
  try {
    if (!asked.plan) report({ step: "planning" });
    // The scope and the earlier questions are the interface's own: a model never sets them.
    const plan = asked.plan ?? { ...(await backend.aiPlan(question, earlier, run.token)), messageId: null, earlier };
    if (run.stopped) return false;
    report({ step: "searching", plan });
    const found = await backend.aiSearch(question, plan);
    if (run.stopped) return false;
    if (isLocal(plan)) {
      report({ busy: false, step: null, found, result: null });
      return true;
    }
    report({ step: "answering", found });
    const all = await everyMatch(get().settings, question, plan, found);
    if (run.stopped) return false;
    if (all && asked.readAll) {
      asked.readAll(all);
      return true;
    }
    const result = all && readsUnasked(get().settings, all) ? await backend.aiReadAll(question, plan, all.ids, run.token) : await get().runAi({ kind: "ask", question, plan }, run);
    if (run.stopped || !result) return false;
    report({ busy: false, step: null, result });
    return true;
  } catch (e) {
    const failed = errorText(e);
    if (run.stopped || failed === STOPPED) return false;
    report({ busy: false, step: null, failed });
    return true;
  }
}
