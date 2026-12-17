// The list's rows in the order they are drawn, each with the messages it stands for: what the
// keyboard steps through, a Shift-click range takes, Select all ticks and an action opens next.
import { kindGroups, otherRows, sections, viewGroups } from "../lib/listOrder";
import type { Kind } from "../lib/kinds";
import type { MessageSummary } from "../types";
import { currentFolder } from "./accounts";
import type { AppState } from "./types";

type ListState = Pick<AppState, "settings" | "folders" | "folderId" | "tab" | "query" | "sortBy" | "items" | "pinned" | "kinds" | "kindsFailed" | "openSenders" | "kept">;

/** The Inbox's Other tab, drawn in groups by kind once the kinds are read. */
export const otherTab = (s: ListState) =>
  s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox" && s.tab === "other" && !s.query.trim() && s.sortBy === "date";
export const kindsShown = (s: ListState) => otherTab(s) && !s.kindsFailed && s.items.some((m) => m.id in s.kinds);

/** The views of one kind of mail (frame 7), by their folder ids. */
export const KIND_VIEWS: Record<number, Kind> = { [-14]: "newsletter", [-15]: "notice" };
/** The kind of the view shown, drawn by period with a sender's read mail folded; else null. */
export const kindView = (s: ListState): Kind | null => (s.folderId !== null && KIND_VIEWS[s.folderId] && !s.query.trim() && s.sortBy === "date" ? KIND_VIEWS[s.folderId] : null);

export function drawnRows(s: ListState): { message: MessageSummary; ids: number[] }[] {
  const parts = sections(s.items, s.pinned, !!s.query.trim(), s.settings.pinned_top !== "off");
  const one = (m: MessageSummary) => ({ message: m, ids: [m.id] });
  const view = kindView(s);
  if (view) return [...parts.pinned.map(one), ...otherRows(viewGroups([...parts.aside, ...parts.rest], view, s.settings.group_by_sender !== "off", new Set(s.openSenders), new Set(s.kept), new Date()))];
  if (!kindsShown(s)) return [...parts.pinned, ...parts.aside, ...parts.rest].map(one);
  const groups = kindGroups([...parts.aside, ...parts.rest], s.kinds, s.settings.group_by_sender !== "off", new Set(s.openSenders), new Set(s.kept));
  return [...parts.pinned.map(one), ...otherRows(groups)];
}

/** On the Other tab or in a view of one kind, a sender's mail of the same kind as this message,
 * newest first, when there is more than one: selecting it shows them together in the reading pane
 * (frames 7b, 7). */
export function senderMail(s: ListState, id: number): MessageSummary[] | null {
  const view = kindView(s);
  if ((!view && !kindsShown(s)) || s.settings.group_by_sender === "off") return null;
  const m = s.items.find((x) => x.id === id);
  if (!m) return null;
  const key = m.fromAddress.toLowerCase();
  const same = s.items.filter((x) => x.fromAddress.toLowerCase() === key && (view || (s.kinds[x.id] ?? "person") === (s.kinds[m.id] ?? "person")));
  return same.length > 1 ? same : null;
}
