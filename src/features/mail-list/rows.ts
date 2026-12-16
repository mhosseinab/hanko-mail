// The list as drawn: a Pinned group, a Set aside group (in Snoozed), then a group per day ("Today", "Yesterday", …).
import { groupLabel, listTime } from "../../lib/dates";
import { isSetAside } from "../../lib/snooze";
import type { MatchedFile, MessageSummary } from "../../types";

/** A label repeats when the list is not in date order, so a group is known by its first message. */
type ListEntry = { kind: "group"; label: string; firstId: number } | { kind: "row"; message: MessageSummary };

export function entries(items: MessageSummary[], pinned: MessageSummary[], now: Date, searching: boolean): ListEntry[] {
  const out: ListEntry[] = [];
  if (!searching && pinned.length) {
    out.push({ kind: "group", label: "Pinned", firstId: pinned[0].id });
    for (const m of pinned) out.push({ kind: "row", message: m });
  }
  const aside = searching ? [] : items.filter((x) => !x.pinned && isSetAside(x.snoozedUntil));
  if (aside.length) {
    out.push({ kind: "group", label: "Set aside", firstId: aside[0].id });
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
