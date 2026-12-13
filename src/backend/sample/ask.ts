// Ask Hanko in the sample backend: a question answered from the best matches, or from all of them.
// Patterns and canned lines stand in for the model; searching, holding back and stopping are as in the engine.
import type { Backend } from "../index";
import type { AiAnswer, AiHidden, AiPreview, AiProgress, MessageDetail, SearchPlan } from "../../types";
import { answerFrom, fails, plainAnswer, readBatch } from "./askAnswer";
import { neverSent, search, threadOf } from "./askFind";
import { planOf } from "./askPlan";
import { messages } from "./data";
import { sourceOf } from "./files";
import { STOPPED, host, log, stop, think } from "./history";
import { find } from "./state";

type AskApi = Pick<Backend, "aiPlan" | "aiSearch" | "aiStop" | "aiReadAllPreview" | "aiReadAll" | "onAiProgress">;

/** How many messages go in one request, as in the engine. */
const BATCH = 6;
const INSTRUCTION = "Answer the question from the numbered mail, and name the message each fact comes from.";
const NOTHING = "No mail on this computer that may be sent matches this question, so nothing was sent.";

const progressListeners = new Set<(progress: AiProgress) => void>();

/** Names and addresses as placeholders, the same one for the same person throughout. */
function masked(text: string, sources: MessageDetail[]): { text: string; hidden: AiHidden[] } {
  const people = [...new Set(sources.map((m) => m.fromName))].map((value, i) => ({ placeholder: `[Person ${i + 1}]`, value }));
  const emails = [...new Set(text.match(/[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g))].map((value, i) => ({ placeholder: `[EMAIL_${i + 1}]`, value }));
  const hidden = [...emails, ...people]; // an address before the names that may stand in it
  for (const { placeholder, value } of hidden) text = text.replaceAll(value, placeholder);
  return { text, hidden };
}

const mailText = (question: string, sources: MessageDetail[], first = 1) =>
  `The question: ${question}\n\nThe mail:\n\n${sources.map((m, i) => `[${first + i}] From: ${m.fromName}\nSubject: ${m.subject}\n\n${m.plain}`).join("\n\n---\n\n")}`;

/** The design's answer (frames 02 and 04) and the two messages it cites: Lena's checklist, then Theo's approval. */
const DESIGNED = "Your next steps\n\nReview the three open checklist items, then send Lena your sign-off by Friday at 15:00. [1]\n\nTheo has already approved the release notes. [2]";
function designed(question: string, plan: SearchPlan): MessageDetail[] | null {
  const [lena, theo] = ["Launch checklist — final review", "Release notes are approved"].map((s) => messages.find((m) => m.subject === s));
  const about = plan.messageId === null || threadOf(plan.messageId).includes(lena!);
  return lena && theo && about && /\bneed to do\b|\bsign-?off\b/i.test(question) ? [lena, theo] : null;
}

/** What one question sends: at most six messages, the latest of a conversation or the best of all mail. */
function prepare(question: string, asked?: SearchPlan) {
  const { found, allowed } = search(question, asked);
  const { messageId } = found.plan;
  const sources = messageId === null ? allowed.slice(0, BATCH) : allowed.slice(-BATCH);
  const opened = messageId === null ? undefined : find(messageId);
  const held = (opened && neverSent(opened)) ?? (sources.length ? null : NOTHING);
  return { plan: found.plan, sources, matching: allowed.length, held, ...masked(mailText(question, sources), sources) };
}

export function previewAsk(question: string, asked?: SearchPlan): AiPreview {
  const { text, hidden, held } = prepare(question, asked);
  return { host: host(), instruction: INSTRUCTION, text: held ? "" : text, hidden: held ? [] : hidden, held };
}

export async function runAsk(question: string, asked?: SearchPlan, edited?: string, token?: string): Promise<AiAnswer> {
  const { plan, sources, matching, held, text } = prepare(question, asked);
  const requestId = log("ask", question, edited ?? text, held, null);
  if (held) return { ...plainAnswer("", requestId), held, tookMs: null, requests: 0 };
  await think(requestId, token);
  const about = { requestId, matching, requests: 1, incomplete: null };
  const drawn = designed(question, plan);
  if (drawn) return { ...answerFrom([], sources, about), text: DESIGNED, sources: drawn.map(sourceOf) };
  if (/\burgent\b/i.test(question)) return { ...answerFrom([], sources, about), text: "Nothing in this mail is marked as urgent." };
  return answerFrom([readBatch(question, plan.operation === "extract", sources)], sources, about);
}

const batches = (list: MessageDetail[]) => Array.from({ length: Math.ceil(list.length / BATCH) }, (_, i) => list.slice(i * BATCH, (i + 1) * BATCH));
/** An answer drawn from several parts takes one request more, to word it from the facts. */
const lastRequest = (plan: SearchPlan, parts: number) => (plan.operation !== "extract" && parts > 1 ? 1 : 0);

export const ask: AskApi = {
  aiPlan: async (question, earlier = [], token) => {
    const requestId = log("search", question, [...earlier.map((q) => `Asked before: ${q}`), `The question: ${question}`].join("\n"), null, null);
    await think(requestId, token);
    return planOf(question, earlier);
  },
  aiSearch: async (question, plan) => search(question, plan).found,
  aiStop: async (token) => stop(token),

  aiReadAllPreview: async (question, plan) => {
    const { found, allowed } = search(question, plan);
    const parts = batches(allowed);
    const { text, hidden } = masked(parts.map((part, i) => mailText(question, part, i * BATCH + 1)).join("\n\n"), allowed);
    const withoutText = found.messages.filter((m) => !find(m.id)?.plain).length;
    return { host: host(), instruction: INSTRUCTION, ids: allowed.map((m) => m.id), requests: parts.length + lastRequest(found.plan, parts.length), heldBack: found.heldBack, withoutText, text, hidden };
  },

  aiReadAll: async (question, asked, ids, token) => {
    const { found, allowed } = search(question, asked);
    if (ids.some((id) => !found.messages.some((m) => m.id === id) && !allowed.some((m) => m.id === id))) throw "These messages do not belong to this question.";
    const list = ids.flatMap((id) => allowed.find((m) => m.id === id) ?? []); // one held back since is skipped
    const extract = found.plan.operation === "extract";
    const parts = batches(list);
    const facts: ReturnType<typeof readBatch>[] = [];
    let [requestId, requests, read] = [0, 0, 0];
    let incomplete: string | null = null;
    const send = async (text: string) => {
      requestId = log("ask", question, masked(text, list).text, null, null);
      requests += 1;
      await think(requestId, token);
    };
    try {
      for (const [i, part] of parts.entries()) {
        await send(mailText(question, part, read + 1));
        if (fails(part, i)) throw "The model ran out of memory.";
        facts.push(readBatch(question, extract, part, read + 1));
        read += part.length;
        progressListeners.forEach((l) => l({ token, read, total: list.length }));
      }
      if (lastRequest(found.plan, parts.length)) await send(`The question: ${question}\n\nThe facts:\n\n${facts.map((f) => f.text).join("\n\n")}`);
    } catch (e) {
      if (!read) throw e;
      incomplete = e === STOPPED ? STOPPED : String(e);
    }
    return answerFrom(facts, list.slice(0, read), { requestId, matching: allowed.length, requests, incomplete });
  },

  onAiProgress: (listener) => {
    progressListeners.add(listener);
    return () => void progressListeners.delete(listener);
  },
};
