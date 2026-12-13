// The search box language: free words, "phrases" and operators such as from: and before:, as the
// engine reads it (src-tauri/src/search.rs). A question's plan can be written in it.
import type { SearchPlan } from "../types";

/** Every plan starts from this; `earlier` are the questions asked before it, never their answers. */
export const EMPTY_PLAN: SearchPlan = { operation: "answer", words: [], from: "", to: "", after: "", before: "", unread: false, flagged: false, hasAttachment: false, messageId: null, earlier: [] };

const DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Local midnight of "2026-12-01", or of the day `later` days after it. */
function day(text: string, later = 0): Date | null {
  const d = DAY.exec(text);
  return d && new Date(Number(d[1]), Number(d[2]) - 1, Number(d[3]) + later);
}
const isoDay = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

const quoted = (value: string) => {
  const clean = value.replace(/"/g, "").trim();
  return /\s/.test(clean) ? `"${clean}"` : clean;
};

/**
 * A plan as search words. A conversation cannot be written in it. The box finds mail that has every word and a plan mail that
 * has any, so only the first word goes in, in the shortest form the plan has ("invoice" also finds "invoices").
 */
export function planQuery(plan: SearchPlan): string {
  const first = plan.words[0] ?? "";
  const word = plan.words.filter((w) => w && first.startsWith(w)).sort((a, b) => a.length - b.length)[0] ?? "";
  const end = day(plan.before, 1); // the plan's last day counts; before: leaves its day out
  return [
    plan.from && `from:${quoted(plan.from)}`,
    plan.to && `to:${quoted(plan.to)}`,
    plan.after && `after:${plan.after}`,
    end && `before:${isoDay(end)}`,
    plan.unread && "is:unread",
    plan.flagged && "is:flagged",
    plan.hasAttachment && "has:attachment",
    quoted(word),
  ].filter(Boolean).join(" ");
}

interface ParsedQuery {
  words: string[];
  from: string[];
  to: string[];
  subject: string[];
  unread: boolean;
  flagged: boolean;
  hasAttachment: boolean;
  /** Unix seconds: mail on or after, and mail before. */
  after: number | null;
  before: number | null;
}

/** Reads the search box, lower-cased. An operator that is not known is searched for as typed. */
export function parseQuery(query: string): ParsedQuery {
  const p: ParsedQuery = { words: [], from: [], to: [], subject: [], unread: false, flagged: false, hasAttachment: false, after: null, before: null };
  const tokens = (query.toLowerCase().match(/(?:"[^"]*"?|[^\s"])+/g) ?? []).map((t) => t.replace(/"/g, "")).filter((t) => t.trim());
  for (const token of tokens) {
    const [, key, value] = /^([a-z]+):(.+)$/.exec(token) ?? ["", "", ""];
    const date = day(value);
    if (key === "from" || key === "to" || key === "subject") p[key].push(value);
    else if (token === "is:unread") p.unread = true;
    else if (token === "is:flagged") p.flagged = true;
    else if (token === "has:attachment") p.hasAttachment = true;
    else if ((key === "after" || key === "before") && date) p[key] = date.getTime() / 1000;
    else p.words.push(token);
  }
  return p;
}
