import { useApp } from "../state";
import { SET_ASIDE } from "../lib/snooze";
import { useKeymap } from "./keymap";

/** The message list's shortcuts (scope "list"), bound while a list is on screen. */
export function ListKeys() {
  const s = useApp();
  const visible = s.visibleMessages();
  const flagOf = (id: number) => visible.find((m) => m.id === id)?.flagged;
  useKeymap("list", {
    next: () => s.step(1),
    previous: () => s.step(-1),
    // Enter opens the first message, or the sender group selected (frame 7e); Left and Right close and open it.
    open: () => (s.messageId === null ? visible[0] && void s.selectMessage(visible[0].id) : s.foldGroup(true)),
    closeGroup: () => s.foldGroup(false),
    openGroup: () => s.foldGroup(true),
    archive: () => void s.moveAsking(s.targets(), { role: "archive" }),
    delete: () => void s.deleteAsking(s.targets()),
    flag: () => s.targets().forEach((id) => void s.setFlags(id, { flagged: !flagOf(id) })),
    markUnread: () => s.targets().forEach((id) => void s.setFlags(id, { unread: true })),
    setAside: () => void s.snooze(s.targets(), SET_ASIDE),
    markRead: () => s.targets().forEach((id) => void s.setFlags(id, { unread: false })),
    undo: () => s.undoLast(),
    selectAll: () => void useApp.getState().selectAllRows(),
    // The menus belong to the open message's actions.
    snooze: () => s.messageId !== null && s.setPicker("snooze"),
    moveTo: () => s.messageId !== null && s.setPicker("move"),
  });
  return null;
}
