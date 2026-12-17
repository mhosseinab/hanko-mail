// The rows of a sender group in the message list (frames 7c–7f): the group's row or header, the
// messages of an open group, and "Show all". The group's own actions act on all of the sender's mail
// in the view (state/senderGroups.ts); a message's act on that message only.
import type { MouseEvent, ReactNode } from "react";
import { useApp } from "../../state";
import { GroupChild, ShowAllRow, SHOW_ALL_HEIGHT, childHeight } from "../../ui/GroupChild";
import { GroupRow, GROUP_HEADER_HEIGHT } from "../../ui/GroupRow";
import { ROW_HEIGHT, type Density } from "../../ui/MailRow";
import type { MessageSummary } from "../../types";
import { initialsOf, timeOf } from "./rows";
import type { VirtualItem } from "./VirtualRows";

type Store = ReturnType<typeof useApp.getState>;
type Entry =
  | { kind: "sender"; message: MessageSummary; ids: number[]; key: string; open: boolean; mail: MessageSummary[] }
  | { kind: "row"; message: MessageSummary; child?: { key: string; last: boolean } }
  | { kind: "more"; message: MessageSummary; key: string; count: number };

interface GroupContext {
  s: Store;
  now: Date;
  density: Density;
  bulk: boolean;
  hoverId?: number;
  /** Whether the entry before this one is a group's header (its first message adds the block's top). */
  afterHeader: boolean;
  /** Wraps a row to drag these messages, prefetch it and open its menu on `menuIds`. */
  wrap: (m: MessageSummary, ids: () => number[], menuIds: () => Promise<number[]>, row: ReactNode, group?: string) => ReactNode;
}

const messages = (n: number) => (n === 1 ? "1 message" : `${n} messages`);

/** A sender group's entry as a list row, or null for a plain message. */
export function groupItem(e: Entry, c: GroupContext): VirtualItem | null {
  const { s, now } = c;
  if (e.kind === "more") return { key: `more-${e.key}`, height: SHOW_ALL_HEIGHT, render: () => <ShowAllRow count={e.count} onClick={() => s.showAll(e.key)} /> };
  const m = e.message;
  if (e.kind === "row") {
    if (!e.child) return null;
    const first = c.afterHeader;
    const select = (ev: MouseEvent) => void s.selectMessage(m.id, ev.shiftKey ? "range" : ev.ctrlKey || ev.metaKey ? "toggle" : "message");
    const row = (
      <GroupChild
        subject={m.subject || "(no subject)"} snippet={m.preview} time={timeOf(m, now)} unread={m.unread} first={first} last={e.child.last}
        selected={c.bulk ? s.selected.includes(m.id) : s.messageId === m.id && s.senderGroup !== e.child.key} hover={c.hoverId === m.id}
        onClick={select}
        actions={{ archive: () => void s.moveMessages([m.id], { role: "archive" }), remove: () => void s.deleteMessages([m.id]), snooze: () => void s.snooze([m.id], Math.floor(now.getTime() / 1000) + 86400) }}
      />
    );
    return { key: `child-${m.id}`, height: childHeight(first, e.child.last), render: () => c.wrap(m, () => [m.id], async () => [m.id], row) };
  }
  const { key, open, mail } = e;
  const unread = mail.filter((x) => x.unread).length;
  const name = m.fromName || m.fromAddress;
  const click = (ev: MouseEvent) => void (ev.shiftKey ? s.selectMessage(m.id, "range") : ev.ctrlKey || ev.metaKey ? s.checkGroup(key) : s.selectMessage(m.id));
  const row = (
    <GroupRow
      sender={name} initials={initialsOf(name)} count={mail.length} open={open}
      subject={m.subject || "(no subject)"} snippet={m.preview} time={timeOf(m, now)}
      meta={`${messages(mail.length)}${unread ? ` · ${unread} unread` : ""}`} unread={unread > 0}
      selected={!c.bulk && s.messageId === m.id && (s.senderGroup === key || (!open && !s.senderGroup))}
      checked={c.bulk && s.selected.includes(m.id)} hover={c.hoverId === m.id} density={c.density}
      onClick={click} onToggle={() => s.toggleSender(key)} onCheck={() => void s.checkGroup(key)}
      actions={{ markRead: () => void s.actOnGroup(key, "read"), archive: () => void s.actOnGroup(key, "archive"), remove: () => void s.actOnGroup(key, "delete") }}
    />
  );
  return {
    key: `group-${key}-${m.id}`,
    height: open ? GROUP_HEADER_HEIGHT : ROW_HEIGHT[c.density],
    render: () => c.wrap({ ...m, unread: unread > 0 }, () => s.dragIds(key), () => s.groupIds(key), row, key),
  };
}
