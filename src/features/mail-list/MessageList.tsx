import { useRef, useState, type MouseEvent } from "react";
import { EmptyState } from "../../patterns/EmptyState";
import { GroupLabel } from "../../patterns/GroupLabel";
import { card, STATES } from "../states/states";
import { ListHeader } from "../../patterns/ListHeader";
import { currentFolder, OUTBOX, useApp } from "../../state";
import { OutboxList } from "../outbox/OutboxList";
import { MailRow, ROW_HEIGHT, type Density } from "../../ui/MailRow";
import { Menu, MenuItem } from "../../ui/Menu";
import { entries, initialsOf, timeOf } from "./rows";
import { VirtualRows, type VirtualItem } from "./VirtualRows";
import { RowMenu } from "../actions/RowMenu";
import type { MessageSummary } from "../../types";

// The message list (redesign plan 6.3, Figma 7:328).

type Filter = "all" | "unread" | "flagged" | "focused" | "other";
/** Rows of frame 01 that its json names, by position. */
const ROW_NODES: Record<number, string> = { 0: "7:353", 4: "7:391", 7: "7:418" };
const GROUP_NODES: Record<string, string> = { Today: "7:351", Yesterday: "7:389" };

/** `narrowNodes`: the ids of the narrow frame R01 (15:1737, 15:1743). */
export function MessageList({ hoverId, nodes = false, narrowNodes = false }: { hoverId?: number; nodes?: boolean; narrowNodes?: boolean }) {
  const outbox = useApp((x) => x.folderId === OUTBOX);
  return outbox ? <OutboxList nodes={nodes} narrowNodes={narrowNodes} /> : <Mail hoverId={hoverId} nodes={nodes} narrowNodes={narrowNodes} />;
}

function Mail({ hoverId, nodes = false, narrowNodes = false }: { hoverId?: number; nodes?: boolean; narrowNodes?: boolean }) {
  const s = useApp();
  const menuAnchor = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState(false);
  const [rowMenu, setRowMenu] = useState<{ m: MessageSummary; x: number; y: number } | null>(null);
  const folder = currentFolder(s);
  const density = (s.settings.list_density as Density | undefined) ?? "cozy";
  const searching = !!s.query.trim();
  const now = new Date();
  // "Keep pinned messages at the top" off: pinned mail sits by date with the rest.
  const list = entries(s.items, s.pinned, now, searching || s.settings.pinned_top === "off");
  const visible = s.visibleMessages();
  const bulk = s.checking || s.selected.length > 1;
  const focused = s.settings.focused_inbox === "on" && folder?.role === "inbox";
  // With Focused and Other on, the filters are All, Focused, Other, Unread (frame 22, 33:3317).
  const filters: { value: Filter; label: string }[] = focused
    ? [{ value: "all", label: "All" }, { value: "focused", label: "Focused" }, { value: "other", label: "Other" }, { value: "unread", label: "Unread" }]
    : [{ value: "all", label: "All" }, { value: "unread", label: "Unread" }, { value: "flagged", label: "Flagged" }];

  const open = (id: number, e: MouseEvent) => void s.selectMessage(id, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "single");
  let row = 0;
  // The narrow list draws no day groups (R01, 15:1743).
  const items: VirtualItem[] = list.filter((e) => !(s.narrow && e.kind === "group")).map((e) => {
    if (e.kind === "group") return { key: `g-${e.label}`, height: 28, render: () => <GroupLabel label={e.label} node={nodes ? GROUP_NODES[e.label] : undefined} /> };
    const m = e.message;
    const node = nodes ? ROW_NODES[row++] : undefined;
    return {
      key: m.id,
      height: ROW_HEIGHT[density],
      render: () => (
        <div draggable onDragStart={(ev) => ev.dataTransfer.setData("application/x-hankomail-ids", JSON.stringify(s.selected.includes(m.id) ? s.selected : [m.id]))} onMouseEnter={() => s.prefetch(m.id)} onContextMenu={(ev) => (ev.preventDefault(), setRowMenu({ m, x: ev.clientX, y: ev.clientY }))}>
          <MailRow
            sender={m.fromName || m.fromAddress}
            initials={initialsOf(m.fromName || m.fromAddress)}
            time={timeOf(m, now)}
            subject={m.subject || "(no subject)"}
            snippet={m.preview}
            attachment={m.hasAttachment}
            flagged={m.flagged}
            state={m.unread ? "unread" : "read"}
            selected={bulk ? s.messageId === m.id : s.selected.includes(m.id) || s.messageId === m.id}
            checked={bulk && s.selected.includes(m.id)}
            hover={hoverId === m.id}
            density={density}
            onClick={(ev) => open(m.id, ev)}
            onCheck={() => s.checkMessage(m.id)}
            quick={{
              archive: () => void s.moveMessages([m.id], { role: "archive" }),
              remove: () => void s.deleteMessages([m.id]),
              snooze: () => void s.snooze(m.id, Math.floor(now.getTime() / 1000) + 86400),
              flag: () => void s.setFlags(m.id, { flagged: !m.flagged }),
            }}
            node={node}
          />
        </div>
      ),
    };
  });

  return (
    <div className="flex size-full flex-col">
      <div ref={menuAnchor}>
      <ListHeader
        title={searching ? "Search results" : (folder?.name ?? "")}
        count={searching ? undefined : folder?.unread}
        onMenu={() => setMenu(true)}
        filters={s.narrow ? filters.filter((f) => f.value === "all" || f.value === "unread") : filters}
        narrow={s.narrow ? { note: `${(folder?.unread ?? 0).toLocaleString()} unread` } : undefined}
        filter={s.only}
        onFilter={(f) => s.setOnly(f)}
        sort={{ label: s.sort === "newest" ? "Newest" : "Oldest", onClick: () => s.setSort(s.sort === "newest" ? "oldest" : "newest") }}
        selectAll={{ checked: bulk && s.selected.length >= visible.length && visible.every((m) => s.selected.includes(m.id)), mixed: bulk, onChange: (all) => useApp.setState({ selected: all ? visible.map((m) => m.id) : [] }) }}
        node={s.narrow ? (narrowNodes ? "15:1737" : undefined) : nodes ? "7:329" : undefined}
        parts={nodes ? { title: "7:330", filters: "7:341", tabs: { flagged: "46:4868" } } : undefined}
      />
      </div>
      <Menu anchor={menuAnchor} open={menu} onClose={() => setMenu(false)} label={`${folder?.name ?? "Folder"} actions`}>
        <MenuItem icon="check" label="Mark all as read" onSelect={() => (setMenu(false), folder && void s.markFolderRead(folder))} />
        <MenuItem icon="mail" label="Check for new mail" hint="F5" onSelect={() => (setMenu(false), s.syncNow())} />
      </Menu>
      {rowMenu && <RowMenu m={rowMenu.m} at={rowMenu} onClose={() => setRowMenu(null)} />}
      {s.ready && list.length === 0 && !searching ? (
        <div className="flex p-4">
          <div className="h-[340px] w-full max-w-[389px]">
            <EmptyState {...card(STATES.inboxClear(), s.only !== "all" ? () => s.setOnly("all") : s.folderId !== -1 && folder?.role === "inbox" ? () => s.selectFolder(-1) : undefined)} />
          </div>
        </div>
      ) : (
        <VirtualRows items={items} node={narrowNodes ? "15:1743" : undefined} label="Message list" onNearEnd={() => void s.loadMore()} />
      )}
    </div>
  );
}
