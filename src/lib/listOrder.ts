// The order the message list draws its messages in. The list (features/mail-list/rows.ts) and the
// keyboard, range selection and "open the next one" (state/listOrder.ts) both read it from here.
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

/** One row of the Other tab: a message, or a sender's messages folded into their newest. */
interface SenderRow {
  message: MessageSummary;
  ids: number[];
  /** Set for a sender with several messages. */
  key?: string;
  open: boolean;
}

/** The Other tab's groups in order; "person" is the rest, headed "Other". */
const KIND_ORDER: Kind[] = ["newsletter", "notice", "person"];

/** Newsletters, then Notifications, then the rest; a sender with several messages folded into one
 * row unless `bySender` is off or the sender is in `open`. Mail of no known kind goes with the rest. */
export function kindGroups(items: MessageSummary[], kinds: Partial<Record<number, Kind>>, bySender: boolean, open: Set<string>) {
  return KIND_ORDER.map((kind) => {
    const these = items.filter((m) => (kinds[m.id] ?? "person") === kind);
    const rows: SenderRow[] = [];
    const seen = new Set<string>();
    for (const m of these) {
      const key = m.fromAddress.toLowerCase();
      if (seen.has(key)) continue;
      const same = bySender ? these.filter((x) => x.fromAddress.toLowerCase() === key) : [m];
      if (bySender) seen.add(key);
      rows.push(same.length === 1 ? { message: m, ids: [m.id], open: false } : { message: m, ids: same.map((x) => x.id), key, open: open.has(key) });
    }
    return { kind, ids: these.map((m) => m.id), rows, these };
  }).filter((g) => g.rows.length);
}

/** The rows a reader moves through, with the messages each stands for: a folded sender row is its
 * newest message and stands for all; an opened sender's heading is skipped for its messages. */
export function otherRows(groups: ReturnType<typeof kindGroups>): { message: MessageSummary; ids: number[] }[] {
  return groups.flatMap((g) => g.rows.flatMap((r) => (r.key && r.open ? g.these.filter((m) => r.ids.includes(m.id)).map((m) => ({ message: m, ids: [m.id] })) : [{ message: r.message, ids: r.ids }])));
}
