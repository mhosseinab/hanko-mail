// The list's rows in the order they are drawn, each with the messages it stands for: what the
// keyboard steps through, a Shift-click range takes, Select all ticks and an action opens next.
import { kindGroups, otherRows, sections } from "../lib/listOrder";
import type { MessageSummary } from "../types";
import { currentFolder } from "./accounts";
import type { AppState } from "./types";

type ListState = Pick<AppState, "settings" | "folders" | "folderId" | "tab" | "query" | "sortBy" | "items" | "pinned" | "kinds" | "kindsFailed" | "openSenders">;

/** The Inbox's Other tab, drawn in groups by kind once the kinds are read. */
export const otherTab = (s: ListState) =>
  s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox" && s.tab === "other" && !s.query.trim() && s.sortBy === "date";
export const kindsShown = (s: ListState) => otherTab(s) && !s.kindsFailed && s.items.some((m) => m.id in s.kinds);

export function drawnRows(s: ListState): { message: MessageSummary; ids: number[] }[] {
  const parts = sections(s.items, s.pinned, !!s.query.trim(), s.settings.pinned_top !== "off");
  const one = (m: MessageSummary) => ({ message: m, ids: [m.id] });
  if (!kindsShown(s)) return [...parts.pinned, ...parts.aside, ...parts.rest].map(one);
  const groups = kindGroups([...parts.aside, ...parts.rest], s.kinds, s.settings.group_by_sender !== "off", new Set(s.openSenders));
  return [...parts.pinned.map(one), ...otherRows(groups)];
}
