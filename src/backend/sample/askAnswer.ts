// What the sample "model" says about the messages it is sent, and the checks this computer makes on it:
// a quote or an amount counts as confirmed only when it stands in the message it names.
import type { AiAnswer, AiCheck, AiRow, AiTotal, MessageDetail } from "../../types";
import { keywords } from "./askPlan";
import { sourceOf } from "./files";

type Facts = Pick<AiAnswer, "text" | "checks" | "rows">;

/** What the model gets wrong, by subject, so that an unconfirmed fact and an unconfirmed amount can be seen. */
const MISQUOTED: Record<string, string> = { "Kick-off notes": "The kick-off moved the launch to January.", "Invoice HP-1113": "The total is EUR 1,420.00, due 2026-12-25." };
/** The message after which the model adds a line that comes from no message. */
const INVENTS_AFTER = "Invoice HP-1112";
/** The model fails on the third part of this conversation, see `fails`. */
const FAILS_ON = "Northline Freight";

const squeeze = (text: string) => text.toLowerCase().replace(/\s+/g, " ");
const stands = (m: MessageDetail, quote: string) => squeeze(m.plain).includes(squeeze(quote));

/** The sentence of a message that holds most of the question. */
function bestSentence(m: MessageDetail, words: string[]): string {
  const sentences = m.plain.split(/\n+|(?<=[.!?]) /).filter((s) => /[.!?]$/.test(s.trim()));
  const hits = (s: string) => words.filter((w) => s.toLowerCase().includes(w)).length;
  return [...sentences].sort((a, b) => hits(b) - hits(a))[0] ?? m.plain;
}

/** One line for each message, numbered from `first`. */
function facts(question: string, sources: MessageDetail[], first: number): Facts {
  const words = keywords(question);
  const checks: AiCheck[] = sources.map((m, i) => {
    const quote = MISQUOTED[m.subject] ?? bestSentence(m, words);
    return { source: first + i, quote, confirmed: stands(m, quote) };
  });
  return { text: checks.map((c, i) => `${sources[i].fromName}: ${c.quote} [${c.source}]`).join("\n\n"), checks, rows: [] };
}

function table(sources: MessageDetail[], first: number): Facts {
  const rows = sources.flatMap((m, i): AiRow[] => {
    const quote = MISQUOTED[m.subject] ?? bestSentence(m, ["total"]);
    const [, currency = null, amount] = /(?:([A-Z]{3}) )?([\d,]+\.\d\d)/.exec(quote) ?? [];
    const row: AiRow = { source: first + i, what: m.subject, amount: amount?.replace(/,/g, "") ?? null, currency, due: /\d{4}-\d\d-\d\d/.exec(quote)?.[0] ?? null, quote, confirmed: !!amount && stands(m, quote) };
    return m.subject === INVENTS_AFTER ? [row, { source: 0, what: "Late fee", amount: "25.00", currency: "EUR", due: null, quote: "A late fee of EUR 25.00 applies.", confirmed: false }] : [row];
  });
  return { text: "", checks: [], rows };
}

/** What the model returns for one request. */
export const readBatch = (question: string, extract: boolean, sources: MessageDetail[], first = 1): Facts => (extract ? table(sources, first) : facts(question, sources, first));

export const fails = (sources: MessageDetail[], batch: number) => batch === 2 && sources.some((m) => m.fromName === FAILS_ON);

const byDue = (a: AiRow, b: AiRow) => (a.due ?? "9999").localeCompare(b.due ?? "9999");

/** The confirmed amounts added up in cents, one sum for each currency. */
function totals(rows: AiRow[]): AiTotal[] {
  const sums = new Map<string, number>();
  for (const r of rows) if (r.confirmed && r.amount) sums.set(r.currency ?? "", (sums.get(r.currency ?? "") ?? 0) + Number(r.amount.replace(".", "")));
  return [...sums].map(([currency, cents]) => ({ currency, amount: `${Math.floor(cents / 100)}.${String(cents % 100).padStart(2, "0")}` }));
}

/** The fields every answer has, and nothing checked or counted yet. */
export const plainAnswer = (text: string, requestId: number): AiAnswer => ({
  text, subject: null, requestId, held: null, sources: [], remembered: [], forgotten: [], tookMs: 600, checks: [], rows: [], totals: [], read: 0, matching: 0, requests: 1, incomplete: null,
});

export function answerFrom(parts: Facts[], sources: MessageDetail[], about: { requestId: number; matching: number; requests: number; incomplete: string | null }): AiAnswer {
  const rows = parts.flatMap((p) => p.rows).sort(byDue);
  const count = rows.length === 1 ? "1 amount" : `${rows.length} amounts`;
  const text = rows.length ? `I found ${count} in ${sources.length === 1 ? "1 message" : `${sources.length} messages`}.` : parts.map((p) => p.text).filter(Boolean).join("\n\n");
  return { ...plainAnswer(text, about.requestId), ...about, sources: sources.map(sourceOf), checks: parts.flatMap((p) => p.checks), rows, totals: totals(rows), read: sources.length };
}
