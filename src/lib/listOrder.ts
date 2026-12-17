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

/** One row of a list grouped by sender: a message, or a sender group (frames 7c–7f): a sender's
 * mail of one kind, newest first, drawn as one row (its newest message) until it is opened. */
export interface SenderRow {
  /** The message, or the group's newest. */
  message: MessageSummary;
  /** The message, or every message of the group. */
  ids: number[];
  /** Set for a sender group: the sender's address in lower case. */
  key?: string;
  open: boolean;
  /** The group's mail, newest first; the message alone otherwise. */
  mail: MessageSummary[];
}

/** A row the reader moves through, with the messages it stands for: a message, a sender group's
 * row or header (`group`, its key), or a message of an open group (`child`, the group's key). */
export interface DrawnRow {
  message: MessageSummary;
  ids: number[];
  group?: string;
  child?: string;
}

/** The Other tab's groups in order; "person" is the rest, headed "Other". */
const KIND_ORDER: Kind[] = ["newsletter", "notice", "person"];

/** Up to this many messages of an open group show; more shows the newest five, every unread one
 * and "Show all" (frame 7e). */
const GROUP_SHOWN = 6;

/** The messages an open group shows, unless `all` ("Show all" was chosen). */
export const shownMail = (mail: MessageSummary[], all: boolean) => (all || mail.length <= GROUP_SHOWN ? mail : mail.filter((m, i) => i < GROUP_SHOWN - 1 || m.unread));

/** Newsletters, then Notifications, then the rest. A sender's mail of a kind is one group, unread
 * mail inside it, unless `bySender` is off; a sender in `open` shows theirs. Mail of no known kind
 * goes with the rest. */
export function kindGroups(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>, closed: Set<Kind> = new Set()) {
  return KIND_ORDER.map((kind) => {
    const these = items.filter((m) => (kinds[m.id] ?? "person") === kind);
    const rows: SenderRow[] = [];
    const seen = new Set<string>();
    for (const m of closed.has(kind) ? [] : these) {
      const key = m.fromAddress.toLowerCase();
      if (seen.has(key)) continue;
      const same = bySender ? these.filter((x) => x.fromAddress.toLowerCase() === key) : [m];
      if (bySender) seen.add(key);
      rows.push(same.length > 1 ? { message: m, ids: same.map((x) => x.id), key, open: open.has(key), mail: same } : { message: m, ids: [m.id], open: false, mail: [m] });
    }
    return { kind, ids: these.map((m) => m.id), rows, closed: closed.has(kind) };
  }).filter((g) => g.ids.length);
}

/** The rows a reader moves through: a group's row stands for all its mail, and once opened its
 * header is followed by the messages it shows (all of them for a group in `all`). */
export function otherRows(groups: { rows: SenderRow[] }[], all: Set<string>): DrawnRow[] {
  return groups.flatMap((g) =>
    g.rows.flatMap((r): DrawnRow[] => {
      if (!r.key) return [{ message: r.message, ids: r.ids }];
      const key = r.key;
      return [{ message: r.message, ids: r.ids, group: key }, ...(r.open ? shownMail(r.mail, all.has(key)).map((m) => ({ message: m, ids: [m.id], child: key })) : [])];
    }),
  );
}

/** "This week" for the last seven days, today and yesterday included; then the month or year. */
const period = (m: MessageSummary, now: Date) => {
  const label = groupLabel(new Date(m.date * 1000), now);
  return label === "Today" || label === "Yesterday" ? "This week" : label;
};

/** A view of one kind of mail (frame 7, Newsletters or Notifications): its rows as on the Other
 * tab, under a heading per period of each row's date; a sender's group stays whole under its newest. */
export function viewGroups(items: MessageSummary[], kind: Kind, bySender: boolean, open: Set<string>, now: Date) {
  const [group] = kindGroups(items, Object.fromEntries(items.map((m) => [m.id, kind])), bySender, open);
  const periods = new Map<string, SenderRow[]>();
  for (const r of group?.rows ?? []) periods.set(period(r.message, now), [...(periods.get(period(r.message, now)) ?? []), r]);
  return [...periods].map(([label, rows]) => ({ kind, label, rows, ids: rows.flatMap((r) => r.ids) }));
}
