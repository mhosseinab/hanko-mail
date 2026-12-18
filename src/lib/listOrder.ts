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
  const atTop = new Set(pinned.map(m => m.id));
  const kept = pinnedTop ? items.filter(m => !atTop.has(m.id)) : items;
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

/** One pass in display order. A sender's first message keeps its place when later mail joins it. */
function senderRows(items: MessageSummary[], bySender: boolean, open: Set<string>) {
  const rows: SenderRow[] = [];
  const senders = new Map<string, SenderRow>();
  for (const message of items) {
    const key = bySender ? message.fromAddress.toLowerCase() : "";
    const found = bySender && senders.get(key);
    if (found) {
      found.key = key;
      found.open = open.has(key);
      found.mail.push(message);
      found.ids.push(message.id);
    } else {
      const row = { message, ids: [message.id], open: false, mail: [message] };
      rows.push(row);
      if (bySender) senders.set(key, row);
    }
  }
  return rows;
}

export const groupScope = (s: { folderId: number | null; label?: string | null; only?: string; tab: string }) =>
  JSON.stringify([s.folderId, s.label, s.only, s.tab]);

const groupKey = (scope: string, kind: Kind, sender: string) => JSON.stringify([scope, kind, sender]);

/** Newsletters, then Notifications, then the rest. A closed kind keeps only its heading and ids. */
export function kindGroups(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>, closed: Set<Kind> = new Set(), scope = "") {
  return KIND_ORDER.map((kind) => {
    const these = items.filter((m) => (kinds[m.id] ?? "person") === kind);
    const rows = senderRows(these, bySender, open);
    for (const row of rows) {
      if (!row.key) continue;
      row.key = groupKey(scope, kind, row.key);
      row.open ||= open.has(row.key);
    }
    return { kind, ids: these.map((m) => m.id), rows: closed.has(kind) ? [] : rows, closed: closed.has(kind) };
  }).filter((g) => g.ids.length);
}

/** The rows a reader moves through: a group's row stands for all its mail, and once opened its
 * header is followed by the messages it shows (all of them for a group in `all`). */
export function otherRows(groups: { rows: SenderRow[] }[], all: Set<string>): DrawnRow[] {
  return groups.flatMap((g) =>
    g.rows.flatMap((r): DrawnRow[] => {
      if (!r.key) return [{ message: r.message, ids: r.ids }];
      const key = r.key;
      return [{ message: r.message, ids: r.ids, group: key }, ...(r.open ? shownMail(r.mail, all.has(key) || all.has(r.message.fromAddress.toLowerCase())).map((m) => ({ message: m, ids: [m.id], child: key })) : [])];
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
export function viewGroups(items: MessageSummary[], kind: Kind, bySender: boolean, open: Set<string>, now: Date, scope = "") {
  const periods = new Map<string, SenderRow[]>();
  for (const row of senderRows(items, bySender, open)) {
    if (row.key) {
      row.key = groupKey(scope, kind, row.key);
      row.open ||= open.has(row.key);
    }
    const label = period(row.message, now);
    const rows = periods.get(label);
    if (rows) rows.push(row);
    else periods.set(label, [row]);
  }
  return [...periods].map(([label, rows]) => ({ kind, label, rows, ids: rows.flatMap((r) => r.ids) }));
}
