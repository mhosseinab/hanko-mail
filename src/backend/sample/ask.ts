// Ask Hanko in the sample backend: what the engine does, with words in place of a model. Each question
// takes two requests: the question itself, then what was found for it.
import type { AiHear, Backend } from "../index";
import type { AiAnswer, AiHidden, MessageDetail } from "../../types";
import { factsOf, plainAnswer } from "./askAnswer";
import { search, threadOf } from "./askFind";
import { messages } from "./data";
import { sourceOf } from "./files";
import { STOPPED, host, log, stop, think } from "./history";
import { settings } from "./state";

type AskApi = Pick<Backend, "aiAsk" | "aiPaused" | "aiAllow" | "aiScanDecide" | "aiStop">;

const INSTRUCTION = "Find the answer in the user's mail with the tools, and name the message each fact comes from.";

/** Names and addresses as placeholders, the same one for the same person throughout. */
function masked(text: string, sources: MessageDetail[]): { text: string; hidden: AiHidden[] } {
  const people = [...new Set(sources.map((m) => m.fromName))].map((value, i) => ({ placeholder: `[Person ${i + 1}]`, value }));
  const emails = [...new Set(text.match(/[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g))].map((value, i) => ({ placeholder: `[EMAIL_${i + 1}]`, value }));
  const hidden = [...emails, ...people]; // an address before the names that may stand in it
  for (const { placeholder, value } of hidden) text = text.replaceAll(value, placeholder);
  return { text, hidden };
}

const mailText = (sources: MessageDetail[]) => sources.map((m, i) => `[${i + 1}] From: ${m.fromName}\nSubject: ${m.subject}\n\n${m.plain}`).join("\n\n---\n\n");

/** The design's answer (frames 02 and 04) and the two messages it cites: Lena's checklist, then Theo's approval. */
const DESIGNED = "Your next steps\n\nReview the three open checklist items, then send Lena your sign-off by Friday at 15:00. [1]\n\nTheo has already approved the release notes. [2]";
function designed(question: string, messageId: number | null): MessageDetail[] | null {
  const [lena, theo] = ["Launch checklist — final review", "Release notes are approved"].map((s) => messages.find((m) => m.subject === s));
  const about = messageId === null || threadOf(messageId).includes(lena!);
  return lena && theo && about && /\bneed to do\b|\bsign-?off\b/i.test(question) ? [lena, theo] : null;
}

/** What the model says about what it has read. */
function said(question: string, messageId: number | null, read: MessageDetail[]): Pick<AiAnswer, "text" | "sources"> {
  if (/daily mail briefing|weekly mail review|Find explicit promises/.test(question)) {
    const launch = read.find(m => m.subject === "Launch checklist — final review");
    return launch
      ? { text: "Outstanding request\n\nLena needs a review of the checklist and sign-off by Friday at 15:00. [1]\n\nNo confirmed overdue commitment in the messages reviewed.", sources: [sourceOf(launch)] }
      : { text: "No confirmed changes in the messages reviewed.", sources: [] };
  }
  if (question.includes("Rank up to three outstanding requests")) {
    const launch = read.find(m => m.subject === "Launch checklist — final review");
    return launch
      ? { text: "Review the three open checklist items first. Lena needs your sign-off by Friday at 15:00. [1]", sources: [sourceOf(launch)] }
      : { text: "No open requests found in the mail I could read.", sources: [] };
  }
  const drawn = designed(question, messageId);
  if (drawn) return { text: DESIGNED, sources: drawn.map(sourceOf) };
  if (/\burgent\b/i.test(question)) return { text: "Nothing in this mail is marked as urgent.", sources: [] };
  return { text: factsOf(question, read), sources: read.map(sourceOf) };
}

/** What the model thinks aloud in each of its two requests. */
const THOUGHTS = ["Looking for what the question asks in your mail.", "Reading what was found, to answer from it."];

/** The questions and replies whose next request waits for the user, by token. */
const waiting = new Map<string, { number: number; allow: () => void; end: () => void }>();
/** Up to which request each may go on. */
const allowed = new Map<string, number>();

/** Waits until the user has seen a request, if they look at requests. */
export async function reviewed(token: string, number: number, hear: AiHear, shown: { text: string; hidden: AiHidden[] }): Promise<void> {
  if (settings.get("ai_preview") === "off" || number <= (allowed.get(token) ?? 0)) return;
  await new Promise<void>((allow, end) => {
    waiting.set(token, { number, allow, end: () => end(STOPPED) });
    hear.review({ token, number, host: host(), instruction: INSTRUCTION, ...shown });
  });
}

/** Forgets what was allowed, once the answer is there or the user stopped it. */
export const ended = (token: string) => (waiting.delete(token), allowed.delete(token));

export const ask: AskApi = {
  aiPaused: async () => [],
  aiAsk: async (question, messageId, earlier, token, hear, resume) => {
    // The sample model has no long-running collections or saved progress.
    if (resume) throw new Error("This progress is no longer available. Try again to start over.");
    const { words, allowed: read, leftOut } = search(question, messageId);
    let text = [...earlier.map((e) => `Asked before: ${e.question}`), `The question: ${question}`].join("\n");
    let requestId = 0;
    const request = async (number: number) => {
      const sent = masked(text, read);
      await reviewed(token, number, hear, sent);
      hear.live?.({ token, round: number, thought: THOUGHTS[number - 1], text: "" });
      requestId = log("ask", question, sent.text, null, null);
      await think(requestId, token);
    };
    const step = (n: number, tool: "sql" | "open", about: string) => {
      hear.step({ token, n, tool, about, read: 0, total: 0, done: false });
      const found = tool === "sql" ? (read.length === 1 ? "1 row" : read.length ? `${read.length} rows` : "No rows") : undefined;
      return () => hear.step({ token, n, tool, about, read: 0, total: 0, found, done: true });
    };
    try {
      await request(1);
      step(1, "sql", words.join(" "))();
      if (read.length) step(2, "open", read.length === 1 ? read[0].subject : `${read.length} messages`)();
      text += `\n\nWhat was found:\n\n${mailText(read)}`;
      await request(2);
    } finally {
      ended(token);
    }
    return { ...plainAnswer("", requestId), ...said(question, messageId, read), requests: 2, leftOut };
  },

  // The sample model has no image input and never requests scan approval.
  aiScanDecide: async () => {},
  aiAllow: async (token, upTo = Infinity) => {
    allowed.set(token, upTo);
    const next = waiting.get(token);
    if (!next || next.number > upTo) return;
    waiting.delete(token);
    next.allow();
  },

  aiStop: async (token) => {
    waiting.get(token)?.end();
    stop(token);
  },
};
