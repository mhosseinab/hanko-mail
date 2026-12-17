// The order the message list draws its messages in. The list (features/mail-list/rows.ts) and the
// keyboard, range selection and "open the next one" (state/listOrder.ts) both read it from here.
import { groupLabel } from "./dates";
import { isSetAside } from "./snooze";
import type { Kind } from "./kinds";
import type { MessageSummary } from "../types";

/** Pinned mail first (unless `pinnedTop` is off), then set-aside mail (in Snoozed), then the rest
 * by date. Search results stay in the order they came. */
export function sections(items: MessageSummary[], pinned: MessageSummary[], searching: boolean, pinnedTop: boolean) {
  if (searching) return { pinned: [], aside: [], rest: items };
  const kept = pinnedTop ? items.filter((m) => !m.pinned) : items;
  return { pinned: pinnedTop ? pinned : [], aside: kept.filter((m) => isSetAside(m.snoozedUntil)), rest: kept.filter((m) => !isSetAside(m.snoozedUntil)) };
}

/** One row of the Other tab: a message, or a sender's row with their read mail folded under it. */
interface SenderRow {
  message: MessageSummary;
  /** The message, and the read mail folded under it. */
  ids: number[];
  /** Set for a sender's row with read mail folded under it. */
  key?: string;
  open: boolean;
}

/** The Other tab's groups in order; "person" is the rest, headed "Other". */
const KIND_ORDER: Kind[] = ["newsletter", "notice", "person"];

/** Newsletters, then Notifications, then the rest. Unread mail never folds (frame 7b): a sender's
 * newest message and each unread one (or one in `kept`, read during this visit) keep their rows, and
 * the rest of their mail folds under the last of them, unless `bySender` is off. Mail of no known
 * kind goes with the rest. */
export function kindGroups(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>, kept: Set<number> = new Set()) {
  return KIND_ORDER.map((kind) => {
    const these = items.filter((m) => (kinds[m.id] ?? "person") === kind);
    const rows: SenderRow[] = [];
    const seen = new Set<string>();
    for (const m of these) {
      const key = m.fromAddress.toLowerCase();
      if (seen.has(key)) continue;
      const same = bySender ? these.filter((x) => x.fromAddress.toLowerCase() === key) : [m];
      if (bySender) seen.add(key);
      const shown = same.filter((x, i) => i === 0 || x.unread || kept.has(x.id));
      const folded = same.filter((x) => !shown.includes(x)).map((x) => x.id);
      shown.forEach((x, i) => rows.push(folded.length && i === shown.length - 1 ? { message: x, ids: [x.id, ...folded], key, open: open.has(key) } : { message: x, ids: [x.id], open: false }));
    }
    return { kind, ids: these.map((m) => m.id), rows, these };
  }).filter((g) => g.rows.length);
}

/** The rows a reader moves through, with the messages each stands for: a sender's row stands for
 * the read mail folded under it, and once that is opened each of those is a row of its own. */
export function otherRows(groups: ReturnType<typeof kindGroups>): { message: MessageSummary; ids: number[] }[] {
  return groups.flatMap((g) => g.rows.flatMap((r) => (r.key && r.open ? [r.message, ...g.these.filter((m) => m.id !== r.message.id && r.ids.includes(m.id))].map((m) => ({ message: m, ids: [m.id] })) : [{ message: r.message, ids: r.ids }])));
}

/** "This week" for the last seven days, today and yesterday included; then the month or year. */
const period = (m: MessageSummary, now: Date) => {
  const label = groupLabel(new Date(m.date * 1000), now);
  return label === "Today" || label === "Yesterday" ? "This week" : label;
};

/** A view of one kind of mail (frame 7, Newsletters or Notifications): its rows as on the Other
 * tab, under a heading per period of each row's date; a sender's folded mail stays with their row. */
export function viewGroups(items: MessageSummary[], kind: Kind, bySender: boolean, open: Set<string>, kept: Set<number>, now: Date) {
  const [group] = kindGroups(items, Object.fromEntries(items.map((m) => [m.id, kind])), bySender, open, kept);
  const periods = new Map<string, SenderRow[]>();
  for (const r of group?.rows ?? []) periods.set(period(r.message, now), [...(periods.get(period(r.message, now)) ?? []), r]);
  return [...periods].map(([label, rows]) => ({ kind, label, rows, ids: rows.flatMap((r) => r.ids), these: group.these }));
}
