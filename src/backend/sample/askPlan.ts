// What the sample "model" makes of a question: patterns in place of a model, with the plan the engine's
// model would fill in.
import { EMPTY_PLAN } from "../../lib/query";
import type { SearchPlan } from "../../types";
import { SAMPLE_NOW } from "./clock";
import { messages } from "./data";

const STOP_WORDS = new Set(
  ("a about all allowed am an and any anything are at attached attachment attachments be been came can come could count did do does find flagged for from get give go had has have how i in into is it its last latest list mail mails many me mention mentions message messages month most my need newest of on or our received recent say send sent show so starred tell that the their them there these they this those to today unread us was we week were what when where which who whose why will with would write wrote year yesterday you your email emails").split(" "),
);

/** The words of a text worth searching for, as they would stand in mail: "deliveries" is "delivery". */
export function keywords(text: string): string[] {
  const words = text.toLowerCase().match(/[\p{L}\p{N}]+(?:-[\p{L}\p{N}]+)*/gu) ?? [];
  const kept = words.filter((w) => w.length > 1 && !STOP_WORDS.has(w)).map((w) => (w.length < 5 ? w : w.replace(/ies$/, "y").replace(/([^s])s$/, "$1")));
  return [...new Set(kept)];
}

/** How many of the words stand in a text. */
export const holds = (text: string, words: string[]) => words.filter((w) => text.toLowerCase().includes(w.toLowerCase())).length;

const isoDay = (daysAgo: number, month = 0, date?: number) => {
  const d = new Date(SAMPLE_NOW.getFullYear(), SAMPLE_NOW.getMonth() + month, date ?? SAMPLE_NOW.getDate() - daysAgo);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const sinceMonday = (SAMPLE_NOW.getDay() + 6) % 7;
const TIMES: [RegExp, string, string][] = [
  [/\btoday\b/i, isoDay(0), ""],
  [/\byesterday\b/i, isoDay(1), isoDay(1)],
  [/\bthis week\b/i, isoDay(sinceMonday), ""],
  [/\blast week\b/i, isoDay(sinceMonday + 7), isoDay(sinceMonday + 1)],
  [/\bthis month\b/i, isoDay(0, 0, 1), ""],
  [/\blast month\b/i, isoDay(0, -1, 1), isoDay(0, 0, 0)],
];

function operationOf(question: string): SearchPlan["operation"] {
  if (/\bhow many\b/i.test(question)) return "count";
  if (/\b(invoices?|bills?|payments?)\b/i.test(question) && /\b(due|owe|amounts?|totals?|pay|cost)\b/i.test(question)) return "extract";
  if (/\b(latest|most recent|newest|last(?! (week|month|year)))\b/i.test(question)) return "latest";
  return /^\s*(which|list|show|find)\b|\bcame in\b/i.test(question) ? "list" : "answer";
}

/** Who is named after "from" or "to": a sender in the mail, or any name written with a capital. */
function nameAfter(word: "from" | "to", question: string): string {
  const rest = new RegExp(`\\b${word} (.+)`, "i").exec(question)?.[1] ?? "";
  const known = messages.flatMap((m) => [m.fromName, m.fromName.split(" ")[0]]).sort((a, b) => b.length - a.length);
  return known.find((name) => new RegExp(`^${name}(?![\\p{L}])`, "iu").test(rest)) ?? /^\p{Lu}[\p{L}]+(?: \p{Lu}[\p{L}]+)*/u.exec(rest)?.[0] ?? "";
}

/** Words the mail uses where the question has others. */
const synonyms = (question: string): string[] =>
  /\bneed to do\b|\bsign-?off\b/i.test(question) ? ["sign-off", "approved"]
  : /\bwaiting for\b/i.test(question) ? ["share", "opens"]
  : /\binvoices?\b/i.test(question) ? ["receipt"]
  : [];

export function planOf(question: string, earlier: string[] = []): SearchPlan {
  const from = nameAfter("from", question);
  const to = nameAfter("to", question);
  const named = keywords(`${from} ${to}`);
  const [, after = "", before = ""] = TIMES.find(([time]) => time.test(question)) ?? [];
  const words = [...new Set([...keywords(question).filter((w) => !named.includes(w)), ...synonyms(question)])];
  const plan: SearchPlan = {
    ...EMPTY_PLAN, operation: operationOf(question), words, from, to, after, before, earlier,
    unread: /\bunread\b/i.test(question), flagged: /\b(flagged|starred)\b/i.test(question), hasAttachment: /\battach(ed|ments?)\b/i.test(question),
  };
  // "And from Theo?" asks the same as before, of someone else.
  const base = /^\s*and\b/i.test(question) && earlier.length ? planOf(earlier[earlier.length - 1]) : null;
  return base ? { ...plan, operation: base.operation, words: words.length ? words : base.words, from: from || base.from, to: to || base.to, after: after || base.after, before: after ? before : base.before } : plan;
}
