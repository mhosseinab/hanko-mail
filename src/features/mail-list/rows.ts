// The list as drawn: a Pinned group, a Set aside group (in Snoozed), then a group per day ("Today", "Yesterday", …).
import { briefTime, groupLabel } from "../../lib/dates";
import { kindGroups, sections, viewGroups } from "../../lib/listOrder";
import type { Kind } from "../../lib/kinds";
import type { MatchedFile, MessageSummary } from "../../types";

/** A label repeats when the list is not in date order, so a group is known by its first message. */
type ListEntry =
  | { kind: "group"; label: string; firstId: number; icon?: "news" | "receipt" | "box"; ids?: number[]; group?: Kind; note?: string }
  | { kind: "row"; message: MessageSummary }
  /** A sender's row with their read mail folded under it in one line (`fold`), open or not; once
   * open, the row and the folded mail follow as rows, and the line hangs under the row (frame 7b). */
  | { kind: "sender"; message: MessageSummary; ids: number[]; key: string; open: boolean; fold: string };

export function entries(items: MessageSummary[], pinned: MessageSummary[], now: Date, searching: boolean, pinnedTop = true): ListEntry[] {
  const out: ListEntry[] = [];
  const parts = sections(items, pinned, searching, pinnedTop);
  pinnedGroup(out, parts.pinned);
  if (parts.aside.length) {
    out.push({ kind: "group", label: "Set aside", firstId: parts.aside[0].id, icon: "box" });
    for (const m of parts.aside) out.push({ kind: "row", message: m });
  }
  let last = "";
  for (const m of parts.rest) {
    const label = groupLabel(new Date(m.date * 1000), now);
    if (label !== last) out.push({ kind: "group", label, firstId: m.id });
    last = label;
    out.push({ kind: "row", message: m });
  }
  return out;
}

function pinnedGroup(out: ListEntry[], pinned: MessageSummary[]) {
  if (!pinned.length) return;
  out.push({ kind: "group", label: "Pinned", firstId: pinned[0].id });
  for (const m of pinned) out.push({ kind: "row", message: m });
}

const HEADINGS: Record<Kind, { label: string; icon?: "news" | "receipt" }> = {
  newsletter: { label: "Newsletters", icon: "news" },
  notice: { label: "Notifications", icon: "receipt" },
  person: { label: "Other" },
};

/** "4 earlier from Northstar Updates, all read": the line of a sender's folded read mail; folded
 * notifications that are all receipts are "2 earlier receipts, all read". */
function foldLine(m: MessageSummary, folded: MessageSummary[], kind: Kind) {
  const n = folded.length;
  const receipts = kind === "notice" && folded.every((x) => /\breceipt\b/i.test(x.subject ?? ""));
  return `${n} earlier ${receipts ? (n === 1 ? "receipt" : "receipts") : `from ${m.fromName || m.fromAddress}`}, ${n === 1 ? "read" : "all read"}`;
}

/** The Other tab: pinned mail (unless `pinnedTop` is off), then Newsletters, Notifications and the
 * rest; a sender's read mail folded under their row unless `bySender` is off or the sender is in
 * `open`. Unread mail, and mail in `kept` (read during this visit), keeps its own row. */
export function otherEntries(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>, pinned: MessageSummary[] = [], pinnedTop = true, kept: Set<number> = new Set()): ListEntry[] {
  const out: ListEntry[] = [];
  const parts = sections(items, pinned, false, pinnedTop);
  pinnedGroup(out, parts.pinned);
  for (const g of kindGroups([...parts.aside, ...parts.rest], kinds, bySender, open, kept)) {
    out.push({ kind: "group", label: HEADINGS[g.kind].label, firstId: g.ids[0], icon: HEADINGS[g.kind].icon, ids: g.ids, group: g.kind });
    senderRows(out, g);
  }
  return out;
}

/** A group's rows: a sender's row with the line of their folded mail, and once opened that mail. */
function senderRows(out: ListEntry[], g: ReturnType<typeof kindGroups>[number] | ReturnType<typeof viewGroups>[number]) {
  for (const r of g.rows) {
    if (!r.key) {
      out.push({ kind: "row", message: r.message });
      continue;
    }
    const folded = g.these.filter((m) => m.id !== r.message.id && r.ids.includes(m.id));
    out.push({ kind: "sender", message: r.message, ids: r.ids, key: r.key, open: r.open, fold: foldLine(r.message, folded, g.kind) });
    if (r.open) for (const x of [r.message, ...folded]) out.push({ kind: "row", message: x });
  }
}

/** Newsletters or Notifications as a view of its own (frame 7): pinned mail, then a heading per
 * period ("This week · 3 unread") over the rows of the Other tab's group. */
export function viewEntries(items: MessageSummary[], kind: Kind, bySender: boolean, open: Set<string>, now: Date, pinned: MessageSummary[] = [], pinnedTop = true, kept: Set<number> = new Set()): ListEntry[] {
  const out: ListEntry[] = [];
  const parts = sections(items, pinned, false, pinnedTop);
  pinnedGroup(out, parts.pinned);
  for (const g of viewGroups([...parts.aside, ...parts.rest], kind, bySender, open, kept, now)) {
    const unread = g.these.filter((m) => m.unread && g.ids.includes(m.id)).length;
    out.push({ kind: "group", label: g.label, firstId: g.ids[0], icon: HEADINGS[kind].icon, ids: g.ids, note: unread ? `${unread} unread` : undefined });
    senderRows(out, g);
  }
  return out;
}

/** "in contract.pdf, page 3": the attached file a message was found or read in. */
export const inFile = (f: MatchedFile | null | undefined) => (f ? `in ${f.name}${f.page === null ? "" : `, page ${f.page}`}` : undefined);

export const timeOf = (m: MessageSummary, now: Date) => briefTime(new Date(m.date * 1000), now);
export const initialsOf = (name: string) =>
  name
    // A one-word name in two parts ("GitHub") gives a capital of each.
    .replace(/^([A-Z][a-z]+)([A-Z]\w*)$/, "$1 $2")
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase() || "?";
