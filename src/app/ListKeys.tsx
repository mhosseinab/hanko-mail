import { useApp } from "../state";
import { useKeymap } from "./keymap";

/** The message list's shortcuts (plan 6.3, scope "list"), bound while a list is on screen. */
export function ListKeys() {
  const s = useApp();
  const visible = s.visibleMessages();
  const flagOf = (id: number) => visible.find((m) => m.id === id)?.flagged;
  useKeymap("list", {
    next: () => s.step(1),
    previous: () => s.step(-1),
    open: () => s.messageId === null && visible[0] && void s.selectMessage(visible[0].id),
    archive: () => void s.moveMessages(s.targets(), { role: "archive" }),
    delete: () => void s.deleteMessages(s.targets()),
    flag: () => s.targets().forEach((id) => void s.setFlags(id, { flagged: !flagOf(id) })),
    markUnread: () => s.targets().forEach((id) => void s.setFlags(id, { unread: true })),
    markRead: () => s.targets().forEach((id) => void s.setFlags(id, { unread: false })),
    undo: () => s.undoLast(),
    selectAll: () => useApp.setState({ selected: visible.map((m) => m.id) }),
  });
  return null;
}
