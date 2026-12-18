// The list's rows in the order they are drawn, each with the messages it stands for: what the
// keyboard steps through, a Shift-click range takes, Select all ticks and an action opens next.
import { groupScope, kindGroups, otherRows, sections, viewGroups, type DrawnRow } from "../lib/listOrder";
import { closedKinds, type Kind } from "../lib/kinds";
import type { MessageSummary } from "../types";
import { currentFolder } from "./accounts";
import type { AppState } from "./types";

type ListState = Partial<Pick<AppState, "narrow" | "only" | "label">> & Pick<AppState, "settings" | "folders" | "folderId" | "tab" | "query" | "sortBy" | "items" | "pinned" | "kinds" | "kindsFailed" | "openSenders" | "allSenders">;

/** The Inbox's Other tab, drawn in groups by kind once the kinds are read. */
export const otherTab = (s: ListState) =>
  !s.narrow && s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox" && s.tab === "other" && !s.query.trim() && s.sortBy === "date";
export const kindsShown = (s: ListState) => otherTab(s) && s.settings.other_kinds !== "off" && !s.kindsFailed && s.items.some((m) => m.id in s.kinds);

/** The views of one kind of mail (frame 7), by their folder ids. */
export const KIND_VIEWS: Record<number, Kind> = { [-14]: "newsletter", [-15]: "notice" };
/** The kind of the view shown, drawn by period with a sender's mail in one group; else null. */
export const kindView = (s: ListState): Kind | null => (s.folderId !== null && KIND_VIEWS[s.folderId] && !s.query.trim() && s.sortBy === "date" ? KIND_VIEWS[s.folderId] : null);

export function drawnRows(s: ListState): DrawnRow[] {
  const parts = sections(s.items, s.pinned, !!s.query.trim(), s.settings.pinned_top !== "off");
  const one = (m: MessageSummary) => ({ message: m, ids: [m.id] });
  const view = kindView(s);
  const bySender = s.settings.group_by_sender !== "off";
  const [open, all] = [new Set(s.openSenders), new Set(s.allSenders)];
  if (view) return [...parts.pinned.map(one), ...otherRows(viewGroups([...parts.aside, ...parts.rest], view, bySender, open, new Date(), groupScope(s)), all)];
  if (!kindsShown(s)) return [...parts.pinned, ...parts.aside, ...parts.rest].map(one);
  return [...parts.pinned.map(one), ...otherRows(kindGroups([...parts.aside, ...parts.rest], s.kinds, bySender, open, closedKinds(s.settings), groupScope(s)), all)];
}

/** The sender group whose row or header is this message (its newest) on the Other tab or in a view
 * of one kind: the sender's mail of that kind as loaded, newest first; else null. Selecting it
 * shows them together in the reading pane (frames 7c, 7d). */
export function senderMail(s: ListState, id: number, key?: string): MessageSummary[] | null {
  const row = drawnRows(s).find((r) => r.group && (key ? r.group === key && r.ids.includes(id) : r.message.id === id));
  if (!row) return null;
  const ids = new Set(row.ids);
  return s.items.filter((m) => ids.has(m.id));
}

/** The drawn row of the open message: a group's header while the reading pane lists the group
 * (`senderGroup`), else the message's own row (an open group's child). */
export function currentRow(s: ListState & Pick<AppState, "messageId" | "senderGroup">): { rows: DrawnRow[]; at: number } {
  const rows = drawnRows(s);
  const mine = rows.findIndex((r) => r.message.id === s.messageId && (s.senderGroup ? !!r.group : !r.group));
  return { rows, at: mine >= 0 ? mine : rows.findIndex((r) => r.message.id === s.messageId) };
}

/** "2 of 23 from Papertrail": where the open message sits in its open sender group (frames 7e,
 * 7f), counting the group's loaded mail; null outside a group. */
export function placeInGroup(s: ListState & Pick<AppState, "messageId" | "senderGroup">): string | null {
  const { rows, at } = currentRow(s);
  const row = rows[at];
  const group = row?.child ? rows.find((r) => r.group === row.child) : undefined;
  return group ? `${group.ids.indexOf(row.message.id) + 1} of ${group.ids.length} from ${group.message.fromName || group.message.fromAddress}` : null;
}
