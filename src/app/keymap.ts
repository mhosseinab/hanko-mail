// Every keyboard shortcut, by scope (frame 31). The only
// place keys are bound; the shortcut list is generated from this table.
import { useEffect, useRef } from "react";

type Scope = "list" | "app" | "composer" | "calendar";
type Action =
  | "next" | "previous" | "open" | "closeGroup" | "openGroup" | "archive" | "delete" | "flag" | "markUnread" | "setAside" | "markRead" | "undo" | "selectAll" | "snooze" | "moveTo"
  | "newMessage" | "reply" | "replyAll" | "forward" | "search" | "focusSearch" | "checkMail" | "escape" | "shortcuts" | "send"
  | "settings" | "askHanko" | "goCalendar" | "goToday" | "goMail" | "calendarToday" | "calendarNext" | "calendarPrevious" | "dayView" | "weekView" | "monthView" | "agendaView";

interface Binding {
  action: Action;
  scope: Scope;
  /** As drawn on Windows and Linux; macOS shows ⌘ for Ctrl. */
  keys: string[];
  label: string;
  /** The heading it is listed under in the shortcut list. */
  group: "list" | "writing" | "everywhere" | "calendar";
  /** The keys are pressed one after the other ("g" then "c"), not together. */
  sequence?: boolean;
  /** Bindings with the same row share one line of the list ("Next or previous message ↑ ↓"). */
  row?: string;
}

export const KEYMAP: Binding[] = [
  { action: "previous", scope: "list", keys: ["Up"], label: "Previous message", group: "list", row: "Next or previous message" },
  { action: "next", scope: "list", keys: ["Down"], label: "Next message", group: "list", row: "Next or previous message" },
  { action: "open", scope: "list", keys: ["Enter"], label: "Open", group: "list" },
  { action: "closeGroup", scope: "list", keys: ["←"], label: "Close a sender group", group: "list", row: "Close or open a sender group" },
  { action: "openGroup", scope: "list", keys: ["→"], label: "Open a sender group", group: "list", row: "Close or open a sender group" },
  { action: "archive", scope: "list", keys: ["Backspace"], label: "Archive", group: "list" },
  { action: "delete", scope: "list", keys: ["Delete"], label: "Delete", group: "list" },
  { action: "delete", scope: "list", keys: ["#"], label: "Delete", group: "list" },
  { action: "flag", scope: "list", keys: ["Insert"], label: "Flag or remove the flag", group: "list" },
  { action: "markUnread", scope: "list", keys: ["Ctrl", "U"], label: "Mark as unread", group: "list" },
  { action: "markRead", scope: "list", keys: ["Ctrl", "Q"], label: "Mark as read", group: "list" },
  { action: "setAside", scope: "list", keys: ["E"], label: "Set aside", group: "list" },
  { action: "snooze", scope: "list", keys: ["B"], label: "Snooze", group: "list" },
  { action: "moveTo", scope: "list", keys: ["Ctrl", "Shift", "V"], label: "Move to a folder", group: "list" },
  { action: "undo", scope: "list", keys: ["Ctrl", "Z"], label: "Undo the last action", group: "list" },
  { action: "selectAll", scope: "list", keys: ["Ctrl", "A"], label: "Select all", group: "list" },
  { action: "newMessage", scope: "app", keys: ["Ctrl", "N"], label: "New message", group: "writing" },
  // Single letters, as in Gmail; Ctrl/⌘+R checks for new mail instead.
  { action: "reply", scope: "app", keys: ["R"], label: "Reply", group: "writing" },
  { action: "replyAll", scope: "app", keys: ["Shift", "R"], label: "Reply all", group: "writing" },
  { action: "replyAll", scope: "app", keys: ["A"], label: "Reply all", group: "writing" },
  { action: "forward", scope: "app", keys: ["Ctrl", "F"], label: "Forward", group: "writing" },
  { action: "forward", scope: "app", keys: ["F"], label: "Forward", group: "writing" },
  { action: "search", scope: "app", keys: ["Ctrl", "K"], label: "Search", group: "everywhere", row: "Search mail" },
  { action: "focusSearch", scope: "app", keys: ["/"], label: "Search", group: "everywhere", row: "Search mail" },
  { action: "checkMail", scope: "app", keys: ["Ctrl", "R"], label: "Check for new mail", group: "everywhere" },
  { action: "checkMail", scope: "app", keys: ["F5"], label: "Check for new mail", group: "everywhere" },
  { action: "settings", scope: "app", keys: ["Ctrl", ","], label: "Settings", group: "everywhere" },
  { action: "askHanko", scope: "app", keys: ["Ctrl", "J"], label: "Open or close Ask Hanko", group: "everywhere" },
  { action: "escape", scope: "app", keys: ["Esc"], label: "Close a dialog or menu", group: "everywhere" },
  { action: "shortcuts", scope: "app", keys: ["?"], label: "Show this list", group: "everywhere" },
  { action: "send", scope: "composer", keys: ["Ctrl", "Enter"], label: "Send", group: "writing" },
  { action: "goToday", scope: "app", keys: ["G", "T"], label: "Go to Today", group: "everywhere", sequence: true },
  { action: "goCalendar", scope: "app", keys: ["G", "C"], label: "Go to the calendar", group: "everywhere", sequence: true },
  { action: "goMail", scope: "app", keys: ["G", "M"], label: "Go to mail", group: "everywhere", sequence: true },
  { action: "goMail", scope: "app", keys: ["Ctrl", "1"], label: "Go to mail", group: "everywhere" },
  { action: "goCalendar", scope: "app", keys: ["Ctrl", "2"], label: "Go to the calendar", group: "everywhere" },
  { action: "calendarToday", scope: "calendar", keys: ["T"], label: "Go to today", group: "calendar" },
  { action: "calendarNext", scope: "calendar", keys: ["J"], label: "Next period", group: "calendar", row: "Next or previous period" },
  { action: "calendarPrevious", scope: "calendar", keys: ["K"], label: "Previous period", group: "calendar", row: "Next or previous period" },
  { action: "calendarNext", scope: "calendar", keys: ["→"], label: "Next period", group: "calendar", row: "Next or previous period" },
  { action: "calendarPrevious", scope: "calendar", keys: ["←"], label: "Previous period", group: "calendar", row: "Next or previous period" },
  { action: "dayView", scope: "calendar", keys: ["D"], label: "Day view", group: "calendar" },
  { action: "weekView", scope: "calendar", keys: ["W"], label: "Week view", group: "calendar" },
  { action: "monthView", scope: "calendar", keys: ["M"], label: "Month view", group: "calendar" },
  { action: "agendaView", scope: "calendar", keys: ["A"], label: "Agenda", group: "calendar" },
];

const KEY_NAMES: Record<string, string> = { Down: "ArrowDown", Up: "ArrowUp", Esc: "Escape", "←": "ArrowLeft", "→": "ArrowRight" };
/** A sequence's keys must follow each other within this time. */
const SEQUENCE_MS = 1500;
/** The key pressed before the one being handled, and when; kept by one listener for every scope. */
let previous: { key: string; at: number } | null = null;
let current: { key: string; at: number } | null = null;
let tracking = false;
function trackKeys() {
  if (tracking) return;
  tracking = true;
  // The capture phase on window runs before every scope's listener, so they all see the same `previous`.
  window.addEventListener("keydown", (e) => {
    if (["Shift", "Control", "Meta", "Alt"].includes(e.key)) return;
    previous = current;
    current = { key: e.key.toLowerCase(), at: Date.now() };
  }, true);
}
/** The first key of a sequence was pressed just before this one. */
const after = (key: string) => !!previous && previous.key === key.toLowerCase() && Date.now() - previous.at < SEQUENCE_MS;
const PREFIXES = new Set(KEYMAP.filter((b) => b.sequence).map((b) => b.keys[0]));
export const isMac = () => typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

/** True when the event is this binding's keys (Ctrl is ⌘ on macOS). */
function matches(b: Binding, e: KeyboardEvent): boolean {
  if (b.sequence) return !e.ctrlKey && !e.metaKey && !e.altKey && after(b.keys[0]) && e.key.toLowerCase() === b.keys[1].toLowerCase();
  // A key that completes a sequence ("m" after "g") is not also a shortcut of its own.
  if (b.keys.length === 1 && /^[A-Z]$/.test(b.keys[0]) && [...PREFIXES].some(after)) return false;
  const mods = new Set(b.keys.filter((k) => k === "Ctrl" || k === "Shift"));
  const key = b.keys.filter((k) => k !== "Ctrl" && k !== "Shift")[0];
  const ctrl = isMac() ? e.metaKey : e.ctrlKey;
  if (ctrl !== mods.has("Ctrl")) return false;
  // "?" and "/" are typed with or without Shift depending on the layout: only check Shift for letters and named keys.
  if (key.length > 1 || /[A-Z]/.test(key)) {
    if (e.shiftKey !== mods.has("Shift")) return false;
  }
  const want = KEY_NAMES[key] ?? key;
  return e.key.toLowerCase() === want.toLowerCase();
}

/** Typing in a field must not trigger single-key shortcuts. */
const typing = (e: KeyboardEvent) => {
  const t = e.target as HTMLElement | null;
  return !!t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName));
};

/** A single key on a control (a folder, a menu item) belongs to that control, except inside the message list. */
const onControl = (e: KeyboardEvent) => {
  const t = e.target as HTMLElement | null;
  return !!t && !!t.closest("button, a, [role=menuitem], [role=tab], [role=option]") && !t.closest('[aria-label="Message list"]');
};

/** The calendar's keys and the g sequences also work on a plain button, radio or link, the usual
 * focus after a click; not on a menu, tab or option, in a dialog, with Alt, Ctrl or ⌘, or on the
 * arrow keys a radio group uses itself. */
const overControl = (b: Binding, e: KeyboardEvent) => {
  const t = e.target as HTMLElement;
  if ((b.scope !== "calendar" && !b.sequence) || e.altKey || e.ctrlKey || e.metaKey) return false;
  if (t.closest("[role=menuitem], [role=tab], [role=option], [role=menu], [role=listbox], [role=dialog], dialog")) return false;
  return !(e.key.startsWith("Arrow") && t.closest("[role=radiogroup]"));
};

/** A modal window is open: the calendar's keys and the g sequences must not act behind it, wherever the focus is. */
const modalOpen = (e: KeyboardEvent) => !!(e.target as HTMLElement | null)?.closest?.("[role=dialog], dialog") || !!document.querySelector("dialog[open]");

/** Binds the given actions of a scope while mounted. `list` and single keys are ignored while typing. */
export function useKeymap(scope: Scope, handlers: Partial<Record<Action, () => void>>) {
  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(() => {
    trackKeys();
    const onKey = (e: KeyboardEvent) => {
      // A key pressed in a dialog is not for the list behind it.
      if (scope === "list" && document.querySelector("dialog[open]")) return;
      for (const b of KEYMAP) {
        if (b.scope !== scope || !latest.current[b.action] || !matches(b, e)) continue;
        const modified = b.keys.includes("Ctrl");
        if ((b.scope === "calendar" || b.sequence) && modalOpen(e)) continue;
        if (typing(e) && (scope === "list" || !modified) && b.action !== "escape") continue;
        if (!modified && onControl(e) && b.action !== "escape" && !overControl(b, e)) continue;
        e.preventDefault();
        latest.current[b.action]!();
        return;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [scope]);
}
