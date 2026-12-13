// Shared state of the sample backend: change listeners and the settings map.
import type { MessageDetail } from "../../types";
import { folders, messages } from "./data";

const listeners = new Set<(accountId: number) => void>();
export const onChanged = (listener: (accountId: number) => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
export const changed = (accountId: number) => listeners.forEach((l) => l(accountId));
/** The outbox's events, as the engine sends them ("outbox-changed", "send-failed"). */
export const outboxListeners = new Set<(id: number) => void>();
export const sendFailedListeners = new Set<(f: { id: number; subject: string; error: string }) => void>();
export const outboxChanged = (id: number) => outboxListeners.forEach((l) => l(id));

export const find = (id: number) => messages.find((m) => m.id === id);
export const named = (m: MessageDetail): MessageDetail => ({ ...m, folderName: folders.find((f) => f.id === m.folderId)?.name ?? "" });
export const desktopOnly = (what: string) => new Error(`${what} works in the desktop app. This browser preview uses sample mail.`);

/** Settings as drawn in the settings frames (12 to 20). */
export const settings = new Map<string, string>([
  ["ai_consent", "yes"],
  ["ai_server", "https://api.example.com/v1"],
  ["ai_model", "small-model"],
  ["ai_key", "set"],
  ["ai_summaries", "on"],
  ["ai_write", "on"],
  ["ai_ask", "on"],
  ["ai_preview", "on"],
  ["ai_read_more", "off"],
  ["ai_never_send", JSON.stringify([{ kind: "account", value: 1 }, { kind: "folder", value: 15 }, { kind: "sender", value: "payroll@northstar.example" }])],
  ["theme", "system"],
  ["font", "inter"],
  ["text_size", "15"],
  ["focused_inbox", "off"],
  ["undo_send", "10"],
  ["block_images", "on"],
  ["list_density", "cozy"],
  ["reading_pane", "right"],
  ["nav_expanded", "[]"],
]);
