// The search box language: free words, "phrases" and operators such as from: and before:, as the
// engine reads it (src-tauri/src/search.rs).

const DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Local midnight of "2026-12-01", or of the day `later` days after it. */
function day(text: string, later = 0): Date | null {
  const d = DAY.exec(text);
  return d && new Date(Number(d[1]), Number(d[2]) - 1, Number(d[3]) + later);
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
