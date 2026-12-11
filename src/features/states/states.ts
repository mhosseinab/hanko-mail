// The twelve drawn states (plan, the states table; Figma 16:2031): one wording each, used where
// its condition occurs and by the `states` screen. "Action completed" and "Message sent" are toasts in the app.
import type { EmptyStateProps } from "../../patterns/EmptyState";

type Card = Omit<EmptyStateProps, "action" | "node" | "parts"> & { action: string };

const plural = (n: number, one: string) => `${n.toLocaleString()} ${one}${n === 1 ? "" : "s"}`;

export const STATES = {
  inboxClear: (): Card => ({ tag: "Inbox is clear", icon: "inbox", tone: "brand", title: "You’re all caught up", text: "New messages will appear here.", action: "Back to all mail" }),
  aiOff: (): Card => ({ tag: "AI off", icon: "sparkles", tone: "ai", title: "A little help, when you want it", text: "Turn on AI to summarize threads, draft replies and ask questions.", action: "Set up AI" }),
  aiUnavailable: (why?: string): Card => ({ tag: "AI unavailable", icon: "clock", tone: "warning", title: "Couldn’t reach your model", text: why ? `${why} Check your connection and try again.` : "Your draft is still here. Check your connection and try again.", action: "Try again" }),
  noAnswer: (why?: string): Card => ({ tag: "No grounded answer", icon: "search", tone: "neutral", title: "No answer in these messages", text: why ?? "Try a different question or check the matching messages below.", action: "View messages" }),
  attention: (account: string): Card => ({ tag: "Account attention", icon: "mail", tone: "warning", title: `Reconnect your ${account} account`, text: "Sign in again to continue syncing. Saved mail remains available.", action: "Reconnect" }),
  completed: (n: number): Card => ({ tag: "Action completed", icon: "archive", tone: "success", title: `${plural(n, "conversation")} archived`, text: "Changed your mind? Restore the conversations to your inbox.", action: "Undo archive" }),
  working: (what: string): Card => ({ tag: "AI working", icon: "sparkles", tone: "ai", title: what, text: "This usually takes a few seconds. You can keep reading while Hanko works.", action: "Stop" }),
  sent: (seconds: number): Card => ({ tag: "Message sent", icon: "send", tone: "success", title: "Message sent", text: `It leaves in ${seconds} seconds. Undo to keep editing your draft.`, action: "Undo send" }),
  offline: (): Card => ({ tag: "Offline", icon: "wifi-off", tone: "warning", title: "You’re offline", text: "Saved mail stays readable. New messages send when you reconnect.", action: "Try again" }),
  nothingSelected: (): Card => ({ tag: "Nothing selected", icon: "mail", tone: "neutral", title: "Select a conversation to read", text: "Your mail opens here, beside the list. Use the arrow keys to move through it.", action: "Open newest" }),
  allSelected: (page: number, total: number, where: string): Card => ({ tag: "All selected", icon: "check", tone: "neutral", title: `All ${page} on this page are selected`, text: `Your next action applies to these ${page}. You can extend it to everything in ${where}.`, action: `Select all ${total.toLocaleString()}` }),
  noResults: (query: string): Card => ({ tag: "No results", icon: "search", tone: "neutral", title: `No mail matches “${query}”`, text: "Check the spelling or try fewer words. Older mail may still be on the server.", action: "Search server" }),
};

/** A card's props, with what its action does (none: no button). */
export const card = ({ action, ...c }: Card, run?: () => void, label?: string): EmptyStateProps => ({ ...c, action: run ? { label: label ?? action, onClick: run } : undefined });
