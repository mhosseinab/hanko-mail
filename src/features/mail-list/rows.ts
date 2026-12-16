// The list as drawn: a Pinned group, a Set aside group (in Snoozed), then a group per day ("Today", "Yesterday", …).
import { groupLabel, listTime } from "../../lib/dates";
import { isSetAside } from "../../lib/snooze";
import type { Kind } from "../../lib/kinds";
import type { MatchedFile, MessageSummary } from "../../types";

/** A label repeats when the list is not in date order, so a group is known by its first message. */
type ListEntry =
  | { kind: "group"; label: string; firstId: number; icon?: "news" | "receipt" | "box"; ids?: number[] }
  | { kind: "row"; message: MessageSummary }
  /** Several messages from one sender folded into one row (the newest), open or not. */
  | { kind: "sender"; message: MessageSummary; ids: number[]; key: string; open: boolean };

export function entries(items: MessageSummary[], pinned: MessageSummary[], now: Date, searching: boolean): ListEntry[] {
  const out: ListEntry[] = [];
  if (!searching && pinned.length) {
    out.push({ kind: "group", label: "Pinned", firstId: pinned[0].id });
    for (const m of pinned) out.push({ kind: "row", message: m });
  }
  const aside = searching ? [] : items.filter((x) => !x.pinned && isSetAside(x.snoozedUntil));
  if (aside.length) {
    out.push({ kind: "group", label: "Set aside", firstId: aside[0].id, icon: "box" });
    for (const m of aside) out.push({ kind: "row", message: m });
  }
  let last = "";
  for (const m of searching ? items : items.filter((x) => !x.pinned && !isSetAside(x.snoozedUntil))) {
    const label = groupLabel(new Date(m.date * 1000), now);
    if (label !== last) out.push({ kind: "group", label, firstId: m.id });
    last = label;
    out.push({ kind: "row", message: m });
  }
  return out;
}

const KINDS: { kind: Kind | undefined; label: string; icon?: "news" | "receipt" }[] = [
  { kind: "newsletter", label: "Newsletters", icon: "news" },
  { kind: "notice", label: "Notifications", icon: "receipt" },
  { kind: undefined, label: "Other" },
];

/** The Other tab: Newsletters, then Notifications, then the rest; a sender with several
 * messages folded into one row unless `bySender` is off or the sender is in `open`. */
export function otherEntries(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>): ListEntry[] {
  const out: ListEntry[] = [];
  for (const g of KINDS) {
    const these = items.filter((m) => (g.kind ? kinds[m.id] === g.kind : kinds[m.id] !== "newsletter" && kinds[m.id] !== "notice"));
    if (!these.length) continue;
    out.push({ kind: "group", label: g.label, firstId: these[0].id, icon: g.icon, ids: these.map((m) => m.id) });
    const seen = new Set<string>();
    for (const m of these) {
      const key = m.fromAddress.toLowerCase();
      if (seen.has(key)) continue;
      const same = bySender ? these.filter((x) => x.fromAddress.toLowerCase() === key) : [m];
      if (bySender) seen.add(key);
      if (same.length === 1) {
        out.push({ kind: "row", message: m });
        continue;
      }
      out.push({ kind: "sender", message: m, ids: same.map((x) => x.id), key, open: open.has(key) });
      if (open.has(key)) for (const x of same) out.push({ kind: "row", message: x });
    }
  }
  return out;
}

/** "in contract.pdf, page 3": the attached file a message was found or read in. */
export const inFile = (f: MatchedFile | null | undefined) => (f ? `in ${f.name}${f.page === null ? "" : `, page ${f.page}`}` : undefined);

export const timeOf = (m: MessageSummary, now: Date) => listTime(new Date(m.date * 1000), now);
export const initialsOf = (name: string) =>
  name
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase() || "?";
