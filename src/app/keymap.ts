// Every keyboard shortcut, by scope (frame 31). The only
// place keys are bound; the shortcut list is generated from this table.
import { useEffect, useRef } from "react";

type Scope = "list" | "app" | "composer";
type Action =
  | "next" | "previous" | "open" | "archive" | "delete" | "flag" | "markUnread" | "markRead" | "undo" | "selectAll"
  | "newMessage" | "reply" | "replyAll" | "forward" | "search" | "focusSearch" | "checkMail" | "escape" | "shortcuts" | "send";

interface Binding {
  action: Action;
  scope: Scope;
  /** As drawn on Windows and Linux; macOS shows ⌘ for Ctrl. */
  keys: string[];
  label: string;
  /** The heading it is listed under in the shortcut list. */
  group: "list" | "writing" | "everywhere";
  /** Bindings with the same row share one line of the list ("Next or previous message ↑ ↓"). */
  row?: string;
}

export const KEYMAP: Binding[] = [
  { action: "previous", scope: "list", keys: ["Up"], label: "Previous message", group: "list", row: "Next or previous message" },
  { action: "next", scope: "list", keys: ["Down"], label: "Next message", group: "list", row: "Next or previous message" },
  { action: "open", scope: "list", keys: ["Enter"], label: "Open", group: "list" },
  { action: "archive", scope: "list", keys: ["Backspace"], label: "Archive", group: "list" },
  { action: "delete", scope: "list", keys: ["Delete"], label: "Delete", group: "list" },
  { action: "flag", scope: "list", keys: ["Insert"], label: "Flag or remove the flag", group: "list" },
  { action: "markUnread", scope: "list", keys: ["Ctrl", "U"], label: "Mark as unread", group: "list" },
  { action: "markRead", scope: "list", keys: ["Ctrl", "Q"], label: "Mark as read", group: "list" },
  { action: "undo", scope: "list", keys: ["Ctrl", "Z"], label: "Undo the last action", group: "list" },
  { action: "selectAll", scope: "list", keys: ["Ctrl", "A"], label: "Select all", group: "list" },
  { action: "newMessage", scope: "app", keys: ["Ctrl", "N"], label: "New message", group: "writing" },
  { action: "reply", scope: "app", keys: ["Ctrl", "R"], label: "Reply", group: "writing" },
  { action: "replyAll", scope: "app", keys: ["Ctrl", "Shift", "R"], label: "Reply all", group: "writing" },
  { action: "forward", scope: "app", keys: ["Ctrl", "F"], label: "Forward", group: "writing" },
  { action: "search", scope: "app", keys: ["Ctrl", "K"], label: "Search", group: "everywhere", row: "Search mail" },
  { action: "focusSearch", scope: "app", keys: ["/"], label: "Search", group: "everywhere", row: "Search mail" },
  { action: "checkMail", scope: "app", keys: ["F5"], label: "Check for new mail", group: "everywhere" },
  { action: "escape", scope: "app", keys: ["Esc"], label: "Close a dialog or menu", group: "everywhere" },
  { action: "shortcuts", scope: "app", keys: ["?"], label: "Show this list", group: "everywhere" },
  { action: "send", scope: "composer", keys: ["Ctrl", "Enter"], label: "Send", group: "writing" },
];

const KEY_NAMES: Record<string, string> = { Down: "ArrowDown", Up: "ArrowUp", Esc: "Escape" };
export const isMac = () => typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

/** True when the event is this binding's keys (Ctrl is ⌘ on macOS). */
function matches(b: Binding, e: KeyboardEvent): boolean {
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

/** Binds the given actions of a scope while mounted. `list` and single keys are ignored while typing. */
export function useKeymap(scope: Scope, handlers: Partial<Record<Action, () => void>>) {
  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // A key pressed in a dialog is not for the list behind it.
      if (scope === "list" && document.querySelector("dialog[open]")) return;
      for (const b of KEYMAP) {
        if (b.scope !== scope || !latest.current[b.action] || !matches(b, e)) continue;
        const modified = b.keys.includes("Ctrl");
        if (typing(e) && (scope === "list" || !modified) && b.action !== "escape") continue;
        if (!modified && onControl(e) && b.action !== "escape") continue;
        e.preventDefault();
        latest.current[b.action]!();
        return;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [scope]);
}
