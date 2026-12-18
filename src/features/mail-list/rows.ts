// The list as drawn: a Pinned group, a Set aside group (in Snoozed), then a group per day ("Today", "Yesterday", …).
import { briefTime, groupLabel } from "../../lib/dates";
import { kindGroups, sections, shownMail, viewGroups, type SenderRow } from "../../lib/listOrder";
import type { Kind } from "../../lib/kinds";
import type { MatchedFile, MessageSummary } from "../../types";

/** A label repeats when the list is not in date order, so a group is known by its first message. */
type ListEntry =
  | { kind: "group"; label: string; firstId: number; icon?: "news" | "receipt" | "box"; ids?: number[]; group?: Kind; note?: string; closed?: boolean }
  /** A message; in an open sender group (`child`), one of its messages, `last` ending the block. */
  | { kind: "row"; message: MessageSummary; child?: { key: string; last: boolean } }
  /** A sender group (frames 7c–7f): one row for its newest message until opened, then its header. */
  | { kind: "sender"; message: MessageSummary; ids: number[]; key: string; open: boolean; mail: MessageSummary[] }
  /** "Show all 23" under the messages a long open group shows; `message` is the group's newest. */
  | { kind: "more"; message: MessageSummary; key: string; count: number };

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

/** The Other tab: pinned mail (unless `pinnedTop` is off), then Newsletters, Notifications and the
 * rest; a sender's mail of a kind in one group unless `bySender` is off, opened for a sender in
 * `open`, all of it shown for a sender in `all`. */
export function otherEntries(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>, pinned: MessageSummary[] = [], pinnedTop = true, all: Set<string> = new Set(), closed: Set<Kind> = new Set(), scope = ""): ListEntry[] {
  const out: ListEntry[] = [];
  const parts = sections(items, pinned, false, pinnedTop);
  pinnedGroup(out, parts.pinned);
  for (const g of kindGroups([...parts.aside, ...parts.rest], kinds, bySender, open, closed, scope)) {
    out.push({ kind: "group", label: HEADINGS[g.kind].label, firstId: g.ids[0], icon: HEADINGS[g.kind].icon, ids: g.ids, group: g.kind, closed: g.closed });
    senderRows(out, g.rows, all);
  }
  return out;
}

/** A group's rows: a message, or a sender group; an open group's messages follow its header. */
function senderRows(out: ListEntry[], rows: SenderRow[], all: Set<string>) {
  for (const r of rows) {
    if (!r.key) {
      out.push({ kind: "row", message: r.message });
      continue;
    }
    const key = r.key;
    out.push({ kind: "sender", message: r.message, ids: r.ids, key, open: r.open, mail: r.mail });
    if (!r.open) continue;
    const shown = shownMail(r.mail, all.has(key) || all.has(r.message.fromAddress.toLowerCase()));
    const more = shown.length < r.mail.length;
    shown.forEach((m, i) => out.push({ kind: "row", message: m, child: { key, last: !more && i === shown.length - 1 } }));
    if (more) out.push({ kind: "more", message: r.message, key, count: r.mail.length });
  }
}

/** Newsletters or Notifications as a view of its own (frame 7): pinned mail, then a heading per
 * period ("This week · 3 unread") over the rows of the Other tab's group. */
export function viewEntries(items: MessageSummary[], kind: Kind, bySender: boolean, open: Set<string>, now: Date, pinned: MessageSummary[] = [], pinnedTop = true, all: Set<string> = new Set(), scope = ""): ListEntry[] {
  const out: ListEntry[] = [];
  const parts = sections(items, pinned, false, pinnedTop);
  pinnedGroup(out, parts.pinned);
  for (const g of viewGroups([...parts.aside, ...parts.rest], kind, bySender, open, now, scope)) {
    const unread = g.rows.flatMap((r) => r.mail).filter((m) => m.unread).length;
    out.push({ kind: "group", label: g.label, firstId: g.ids[0], icon: HEADINGS[kind].icon, ids: g.ids, note: unread ? `${unread} unread` : undefined });
    senderRows(out, g.rows, all);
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
