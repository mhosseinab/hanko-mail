import { useRef } from "react";
import { matchesSender, senderList } from "../../lib/senders";
import { useApp } from "../../state";
import { Divider } from "../../ui/Divider";
import { Menu, MenuItem } from "../../ui/Menu";
import type { MessageSummary } from "../../types";

// The context menu of a list row: the same actions as the reading pane's toolbar, on the row (or
// on all ticked rows when it is one of them). The pickers open over the toolbar, on that message,
// and act on the same messages as the menu.

/** `rowIds`: the messages the row stands for (all of a sender group's), when not one of a
 * multi-selection; `group`: that group's key, whose unread mail Mark all read reads. */
export function RowMenu({ m, ids: rowIds = [m.id], group, at, onClose }: { m: MessageSummary; ids?: number[]; group?: string; at: { x: number; y: number }; onClose: () => void }) {
  const s = useApp();
  const anchor = useRef<HTMLSpanElement>(null);
  const ids = s.selected.length > 1 && s.selected.includes(m.id) ? s.selected : rowIds;
  const run = (f: () => void) => () => (onClose(), f());
  const picker = (p: "snooze" | "move" | "label" | "deadline") =>
    run(() => {
      const open = s.messageId === m.id ? Promise.resolve() : s.selectMessage(m.id);
      void open.then(() => s.setPicker(p, ids));
    });
  return (
    <>
      <span ref={anchor} className="fixed size-0" style={{ left: at.x, top: at.y }} />
      <Menu anchor={anchor} open onClose={onClose} label="Message actions" width={260}>
        <MenuItem icon="archive" label="Archive" onSelect={run(() => void s.moveMessages(ids, { role: "archive" }))} />
        <MenuItem icon="trash" label="Delete" onSelect={run(() => void s.deleteMessages(ids))} />
        <MenuItem icon="clock" label="Snooze…" onSelect={picker("snooze")} />
        <MenuItem icon="folder" label="Move to…" onSelect={picker("move")} />
        <MenuItem icon="folder" label="Label…" onSelect={picker("label")} />
        <MenuItem icon="hourglass" label="Set a deadline…" onSelect={picker("deadline")} />
        <Divider />
        {group && m.unread && ids === rowIds ? (
          <MenuItem icon="mail" label="Mark all read" onSelect={run(() => void s.actOnGroup(group, "read"))} />
        ) : (
          <MenuItem icon="mail" label={m.unread ? "Mark as read" : "Mark as unread"} onSelect={run(() => void s.markMany(ids, !m.unread))} />
        )}
        <MenuItem icon="flag" label={m.flagged ? "Remove flag" : "Flag"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { flagged: !m.flagged })))} />
        <MenuItem icon="star" label={m.pinned ? "Unpin" : "Pin to the top"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { pinned: !m.pinned })))} />
        <MenuItem icon="user-star" label={matchesSender(senderList(s.settings.priority_senders), m.fromAddress) ? "Remove from priority senders" : "Mark as priority sender"} onSelect={run(() => void s.togglePriority(m.fromAddress))} />
      </Menu>
    </>
  );
}
