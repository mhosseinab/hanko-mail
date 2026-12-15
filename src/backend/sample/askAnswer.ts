// What the sample "model" says about the messages it has read.
import type { AiAnswer, MessageDetail } from "../../types";
import { keywords } from "./askWords";

/** The sentence of a message that holds most of the question. */
function bestSentence(m: MessageDetail, words: string[]): string {
  const sentences = m.plain.split(/\n+|(?<=[.!?]) /).filter((s) => /[.!?]$/.test(s.trim()));
  const hits = (s: string) => words.filter((w) => s.toLowerCase().includes(w)).length;
  return [...sentences].sort((a, b) => hits(b) - hits(a))[0] ?? m.plain;
}

/** One line for each message, with its number. */
export const factsOf = (question: string, sources: MessageDetail[]) =>
  sources.map((m, i) => `${m.fromName}: ${bestSentence(m, keywords(question))} [${i + 1}]`).join("\n\n");

/** The fields every answer has. */
export const plainAnswer = (text: string, requestId: number): AiAnswer => ({
  text, subject: null, requestId, held: null, canAllow: false, sources: [], remembered: [], forgotten: [], tookMs: 600, requests: 1, incomplete: null, html: null, cut: false, unproven: [], leftOut: 0,
});
