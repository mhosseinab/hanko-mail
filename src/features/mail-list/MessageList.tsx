import { Button } from "../../ui/Button";
import { groupScope } from "../../lib/listOrder";
import { useShallow } from "zustand/react/shallow";
import { useEffect, useState, type MouseEvent, type ReactNode } from "react";
import { EmptyState } from "../../patterns/EmptyState";
import { GroupLabel } from "../../patterns/GroupLabel";
import { card, STATES } from "../states/states";
import { ListHeader } from "../../patterns/ListHeader";
import { currentFolder, kindsShown, kindView, otherTab, OUTBOX, useApp, type AppState } from "../../state";
import { OutboxList } from "../outbox/OutboxList";
import { MailRow, ROW_HEIGHT, type Density } from "../../ui/MailRow";
import { HeaderTools } from "./HeaderTools";
import { ScreenerBar } from "./ScreenerBar";
import { entries, inFile, initialsOf, otherEntries, timeOf, viewEntries } from "./rows";
import { VirtualRows, type VirtualItem } from "./VirtualRows";
import { useDraftItems } from "./draftItems";
import { groupItem } from "./groupItems";
import { RowMenu } from "../actions/RowMenu";
import type { MessageSummary } from "../../types";
import { closedKinds, type Kind } from "../../lib/kinds";
import { matchesSender, senderList } from "../../lib/senders";
import { dueLabel } from "../../lib/deadline";
import { isSetAside } from "../../lib/snooze";

// The message list.

const people = (n: number) => (n === 1 ? "1 person" : `${n} people`);

export function MessageList({ hoverId }: { hoverId?: number }) {
  const outbox = useApp((x) => x.folderId === OUTBOX);
  return outbox ? <OutboxList /> : <Mail hoverId={hoverId} />;
}

// Only changes that affect the list should regroup messages. In particular, sync progress,
// typing a draft or streaming an answer can change the store many times in one second.
function listState({
  settings, folders, folderId, label, kindCounts, tab, query, sortBy, items, pinned, kinds, kindsFailed, openSenders, allSenders,
  selected, checking, messageId, senderKey, otherGroups, deadlines, narrow, only, screenedCount, ready, listStatus, reloadList, hasMore, jump,
  selectMessage, checkMessage, prefetch, groupIds, markMany, toggleKindSection, moveMessages, deleteAsking, snooze, setFlags,
  setOnly, setTab, selectAllRows, selectFolder, loadMore, showAll, checkGroup, dragIds, toggleSender, groupAsking, groupDeleteAsking,
}: AppState) {
  return {
    settings, folders, folderId, label, kindCounts, tab, query, sortBy, items, pinned, kinds, kindsFailed, openSenders, allSenders,
    selected, checking, messageId, senderKey, otherGroups, deadlines, narrow, only, screenedCount, ready, listStatus, reloadList, hasMore, jump,
    selectMessage, checkMessage, prefetch, groupIds, markMany, toggleKindSection, moveMessages, deleteAsking, snooze, setFlags,
    setOnly, setTab, selectAllRows, selectFolder, loadMore, showAll, checkGroup, dragIds, toggleSender, groupAsking, groupDeleteAsking,
  };
}

function Mail({ hoverId }: { hoverId?: number }) {
  const s = useApp(useShallow(listState));
  const [rowMenu, setRowMenu] = useState<{ m: MessageSummary; ids: number[]; group?: string; x: number; y: number } | null>(null);
  const folder = currentFolder(s);
  const density = (s.settings.list_density as Density | undefined) ?? "cozy";
  const searching = !!s.query.trim();
  const now = new Date();
  const drafts = useDraftItems(searching ? undefined : folder, s.only, density, now);
  const priority = senderList(s.settings.priority_senders);
  const other = otherTab(s);
  // Newsletters or Notifications as a view of its own (frame 7).
  const view = kindView(s);
  useEffect(() => {
    if (!other && !view) return;
    const st = useApp.getState();
    void st.loadKinds(st.items.map((m) => m.id));
    if (other) void st.loadOtherGroups();
  }, [other, view, s.items]);
  // "Keep pinned messages at the top" off: pinned mail sits by date with the rest.
  const pinnedTop = s.settings.pinned_top !== "off";
  // Until the kinds are read (or when they cannot be), the Other tab is listed by date.
  const bySender = s.settings.group_by_sender !== "off";
  const [open, all] = [new Set(s.openSenders), new Set(s.allSenders)];
  const list = view ? viewEntries(s.items, view, bySender, open, now, s.pinned, pinnedTop, all, groupScope(s)) : kindsShown(s) ? otherEntries(s.items, s.kinds, bySender, open, s.pinned, pinnedTop, all, closedKinds(s.settings), groupScope(s)) : entries(s.items, s.pinned, now, searching, pinnedTop);
  // Every message the rows on screen stand for, a sender group's loaded mail included.
  const bulk = s.checking || s.selected.length > 1;
  const selected = new Set(s.selected);
  const allChecked = bulk && list.every((e) => {
    if (e.kind === "sender") return e.ids.every((id) => selected.has(id));
    return e.kind !== "row" || selected.has(e.message.id);
  });
  const split = s.settings.focused_inbox === "on" && folder?.role === "inbox";
  const tabs = split ? [{ value: "focused" as const, label: "Focused" }, { value: "other" as const, label: "Other" }] : [];
  // The narrow window keeps its All / Unread row.
  const narrowFilters = [{ value: "all" as const, label: "All" }, { value: "unread" as const, label: "Unread" }];

  // The Screener lists people: one heading, the address in place of the subject, no mail actions.
  const screener = s.folderId === -12 && !searching;
  // A heading counts its group over all of Other once that is read, not only the loaded rows.
  const groupIds = (e: { ids?: number[]; group?: Kind }) => (s.otherGroups && e.group ? s.otherGroups.ids[e.group] : e.ids!);
  const unreadIds = new Set(s.otherGroups?.unread);
  const unreadOf = (ids: number[]) => (other && s.otherGroups ? ids.filter((id) => unreadIds.has(id)) : s.items.filter((m) => ids.includes(m.id) && m.unread).map((m) => m.id));
  const groupNote = (ids: number[]) => {
    const unread = unreadOf(ids).length;
    return unread ? `${ids.length} · ${unread} unread` : `${ids.length}`;
  };
  const select = (id: number, e: MouseEvent) => void s.selectMessage(id, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "single");
  // A row drags, prefetches and opens its menu on the messages it stands for, or on all ticked ones;
  // pointing at a sender group's row reads all of its mail, for a drag.
  const wrap = (m: MessageSummary, ids: () => number[], menuIds: () => Promise<number[]>, row: ReactNode, group?: string) => (
    <div draggable onDragStart={(ev) => {
      const multi = s.selected.length > 1 && selected.has(m.id);
      ev.dataTransfer.setData("application/x-hankomail-ids", JSON.stringify(multi ? s.selected : ids()));
      if (group && !multi) ev.dataTransfer.setData("application/x-hankomail-group", group);
    }} onMouseEnter={() => (s.prefetch(m.id), group && void s.groupIds(group))} onContextMenu={(ev) => (ev.preventDefault(), void menuIds().then((x) => setRowMenu({ m, ids: x, group, x: ev.clientX, y: ev.clientY })))}>
      {row}
    </div>
  );
  // The narrow list draws no day groups.
  const shown = screener ? list.filter((e, i) => e.kind !== "group" || i === 0) : list;
  const items: VirtualItem[] = shown.filter((e) => !(s.narrow && e.kind === "group")).map((e, i) => {
    if (e.kind === "group" && screener) return { key: "g-screener", height: 32, render: () => <GroupLabel tall label="Waiting for you" note={people(s.screenedCount)} /> };
    if (e.kind === "group") return { key: `g-${e.firstId}`, height: e.ids ? 32 : 28, render: () => <GroupLabel tall={!!e.ids} label={e.label} icon={e.icon} note={view ? e.note : e.ids && groupNote(groupIds(e))} action={e.ids && { label: "Mark all read", onClick: () => void s.markMany(unreadOf(groupIds(e)), false) }} fold={e.group && e.group !== "person" && !view ? { open: !e.closed, onToggle: () => void s.toggleKindSection(e.group!) } : undefined} /> };
    const grouped = groupItem(e, { s, now, density, bulk, selected, hoverId, afterHeader: shown[i - 1]?.kind === "sender", wrap });
    if (grouped || e.kind !== "row") return grouped!;
    const m = e.message;
    return {
      key: m.id,
      height: ROW_HEIGHT[density],
      render: () =>
        wrap(m, () => [m.id], async () => [m.id],
          <MailRow
            sender={m.fromName || m.fromAddress}
            initials={initialsOf(m.fromName || m.fromAddress)}
            time={timeOf(m, now)}
            timeIcon={isSetAside(m.snoozedUntil) ? { icon: "box", label: "Set aside" } : undefined}
            subject={screener ? m.fromAddress : m.subject || "(no subject)"}
            snippet={screener ? m.subject : m.preview}
            file={inFile(m.matchedFile)}
            attachment={m.hasAttachment}
            flagged={m.flagged}
            priority={matchesSender(priority, m.fromAddress)}
            due={s.deadlines[m.id] ? dueLabel(s.deadlines[m.id], now) : undefined}
            state={m.unread ? "unread" : "read"}
            selected={bulk ? s.messageId === m.id : selected.has(m.id) || s.messageId === m.id}
            checked={bulk && selected.has(m.id)}
            hover={hoverId === m.id}
            density={density}
            onClick={(ev) => select(m.id, ev)}
            onCheck={() => s.checkMessage(m.id)}
            quick={screener ? undefined : {
              archive: () => void s.moveMessages([m.id], { role: "archive" }),
              remove: () => void s.deleteAsking([m.id]),
              snooze: () => void s.snooze([m.id], Math.floor(now.getTime() / 1000) + 86400),
              flag: () => void s.setFlags(m.id, { flagged: !m.flagged }),
            }}
          />,
        ),
    };
  });

  const rows = drafts.length ? drafts.concat(items) : items;
  return (
    <div className="flex size-full flex-col">
      {s.narrow ? (
        <ListHeader title={folder?.name ?? ""} filters={narrowFilters} filter={s.only === "unread" ? "unread" : "all"} onFilter={(f) => s.setOnly(f)} narrow={{ note: `${(folder?.unread ?? 0).toLocaleString()} unread` }} />
      ) : (
        <ListHeader
          title={searching ? "Search results" : (folder?.name ?? "")}
          count={searching ? undefined : folder?.unread}
          look="underline"
          showTitle={!!view}
          filters={tabs}
          filter={s.tab}
          onFilter={(t) => s.setTab(t)}
          selectAll={drafts.length && !items.length ? undefined : { checked: allChecked, mixed: bulk, onChange: (on) => (on ? void s.selectAllRows() : useApp.setState({ selected: [] })) }}
        >
          <HeaderTools />
        </ListHeader>
      )}
      {folder?.role === "inbox" && !searching && <ScreenerBar />}
      {rowMenu && <RowMenu m={rowMenu.m} ids={rowMenu.ids} group={rowMenu.group} at={rowMenu} onClose={() => setRowMenu(null)} />}
      {s.listStatus === "pageFailed" && !searching && (
        <Button onClick={() => void s.loadMore()}>Couldn’t load more mail. Try again</Button>
      )}
      {s.listStatus === "failed" && !rows.length && !searching ? (
        <EmptyState {...card({ tag:"Mail", icon:"inbox", tone:"warning", title:"Couldn’t load mail", text:"Your messages may still be available.", action:"Try again" }, () => void s.reloadList(false))} />
      ) : s.ready && s.listStatus === "ready" && !s.hasMore && rows.length === 0 && !searching ? (
        <div className="flex p-4">
          <div className="h-[340px] w-full max-w-[389px]">
            <EmptyState {...card(STATES.inboxClear(), s.only !== "all" ? () => s.setOnly("all") : s.folderId !== -1 && folder?.role === "inbox" ? () => s.selectFolder(-1) : undefined)} />
          </div>
        </div>
      ) : (
        <VirtualRows items={rows} label="Message list" onNearEnd={s.listStatus !== "pageFailed" && s.hasMore && folder && !searching ? () => s.loadMore() : undefined} scrollTo={s.jump && { key: s.jump.id, n: s.jump.n }} />
      )}
    </div>
  );
}
