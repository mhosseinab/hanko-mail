// What a question found, in words: amounts, days, counts, and what each answer rests on.
import { longTime } from "../../lib/dates";
import type { SourceItem } from "../../ui/SourceList";
import type { AiAnswer, AiFound, MessageSummary } from "../../types";
import { inFile } from "../mail-list/rows";
import { cited } from "./answer";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const SIGNS: Record<string, string> = { EUR: "€", USD: "$", GBP: "£" };

/** "1 message", "1,204 messages" */
export const messages = (n: number) => `${n.toLocaleString("en-US")} ${n === 1 ? "message" : "messages"}`;
export const matches = (n: number) => `${messages(n)} ${n === 1 ? "matches" : "match"}`;

/** "1200.00" in EUR as "€1,200.00": the digits as they were read, never rounded. An unknown currency stays unsaid. */
export function money(amount: string | null, currency: string | null): string {
  if (amount === null) return "No amount";
  const [, sign, whole, rest] = /^(-?)(\d+)(.*)$/.exec(amount) ?? ["", "", amount, ""];
  const digits = whole.replace(/\B(?=(\d{3})+$)/g, ",") + rest;
  return `${sign}${currency ? (SIGNS[currency] ?? `${currency} `) : ""}${digits}`;
}

/** "2026-12-01" as "1 Dec", with the year when it is not this one. */
export function dayText(day: string, now = new Date()): string {
  const d = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day);
  const month = d && MONTHS[Number(d[2]) - 1];
  return month ? `${Number(d[3])} ${month}${Number(d[1]) === now.getFullYear() ? "" : ` ${d[1]}`}` : day;
}

const DROPPED = { from: "the sender", to: "the recipient", dates: "the dates" };
/** The filters a search went on without: "the sender and the dates". */
export function without(loosened: AiFound["loosened"]): string {
  const names = loosened.map((f) => DROPPED[f]);
  return names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

export const unsearched = (n: number) => (n > 0 ? `${messages(n)} ${n === 1 ? "has" : "have"} no text on this computer, so ${n === 1 ? "its" : "their"} words could not be searched.` : null);

/** The numbers an answer cites that stand for a message. */
export const sourcesOf = (r: AiAnswer) => cited(r.text).filter((k) => r.sources[k - 1]);
/** Something was asked of the model, and nothing came of it. */
export const isEmpty = (r: AiAnswer) => !r.held && (r.sources.length === 0 || (!r.text.trim() && !r.rows?.length));
/** Prose the model gave without saying where it is from. */
export const isUncited = (r: AiAnswer) => !!r.text.trim() && !r.rows?.length && sourcesOf(r).length === 0;
/** Not every message that can be read was read. */
export const isPartial = (r: AiAnswer) => r.read < r.matching || !!r.incomplete;

/** A message as a row of a list. */
export function messageRow(m: MessageSummary, onOpen: (id: number) => void): SourceItem {
  return { id: m.id, title: m.subject || "(no subject)", metadata: `${m.fromName || m.fromAddress} · ${longTime(new Date(m.date * 1000), new Date())}`, file: inFile(m.matchedFile), onOpen: () => onOpen(m.id) };
}

/** An answer to copy: its text, then its table with a tab between the columns. */
export function answerText(r: AiAnswer): string {
  const rows = (r.rows ?? []).map((x) => [x.what, x.due ?? "", money(x.amount, x.currency), x.confirmed ? "" : "Not confirmed"].join("\t").trimEnd());
  const totals = rows.length ? r.totals.map((t) => `${isPartial(r) ? "Partial total" : "Total"}\t\t${money(t.amount, t.currency)}`) : [];
  return [r.text.trim(), [...rows, ...totals].join("\n")].filter(Boolean).join("\n\n");
}

/** "all 15 messages that can be read": `matching` leaves out what may not be read, so it is not all that match. */
export const readable = (r: AiAnswer) =>
  r.read < r.matching ? `${r.read.toLocaleString("en-US")} of the ${messages(r.matching)} that can be read` : `${r.read === 1 ? "the" : "all"} ${messages(r.read)} that can be read`;
/** How much of the mail an answer rests on. */
export const coverage = (r: AiAnswer) => `Read ${readable(r)}`;
/** What accounts for the rest of the messages that match. */
export function leftOut(r: AiAnswer, found: AiFound | null): string | null {
  const n = (found?.total ?? 0) - r.matching;
  return n > 0 ? `${n.toLocaleString("en-US")} of the ${found!.total.toLocaleString("en-US")} that match ${n === 1 ? "is held back or has" : "are held back or have"} no text here` : null;
}

/** "12 found, 5 of them by meaning": words alone would not have found those. */
export const foundLine = (f: AiFound) => (f.byMeaning ? `${f.total.toLocaleString("en-US")} found, ${f.byMeaning.toLocaleString("en-US")} of them by meaning` : matches(f.total));
/** Where a search could not look. */
export const unread = (n: number) => `${messages(n)} ${n === 1 ? "has" : "have"} attached files that are not read yet or cannot be read.`;

/** What to say of filters that were dropped to find anything. */
export const dropped = (f: AiFound) =>
  f.loosened.length === 0 ? null : f.total === 0 ? `Hanko also looked without ${without(f.loosened)}.` : `Nothing matched every filter, so this is without ${without(f.loosened)}.`;
