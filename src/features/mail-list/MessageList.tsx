import { useEffect, useState, type MouseEvent } from "react";
import { EmptyState } from "../../patterns/EmptyState";
import { GroupLabel } from "../../patterns/GroupLabel";
import { card, STATES } from "../states/states";
import { ListHeader } from "../../patterns/ListHeader";
import { currentFolder, drawnRows, kindsShown, kindView, otherTab, OUTBOX, useApp } from "../../state";
import { OutboxList } from "../outbox/OutboxList";
import { MailRow, ROW_HEIGHT, type Density } from "../../ui/MailRow";
import { FoldLine } from "../../ui/FoldLine";
import { HeaderTools } from "./HeaderTools";
import { ScreenerBar } from "./ScreenerBar";
import { entries, inFile, initialsOf, otherEntries, timeOf, viewEntries } from "./rows";
import { VirtualRows, type VirtualItem } from "./VirtualRows";
import { RowMenu } from "../actions/RowMenu";
import type { MessageSummary } from "../../types";
import type { Kind } from "../../lib/kinds";
import { matchesSender, senderList } from "../../lib/senders";
import { dueLabel } from "../../lib/deadline";
import { isSetAside } from "../../lib/snooze";

// The message list.

const people = (n: number) => (n === 1 ? "1 person" : `${n} people`);

export function MessageList({ hoverId }: { hoverId?: number }) {
  const outbox = useApp((x) => x.folderId === OUTBOX);
  return outbox ? <OutboxList /> : <Mail hoverId={hoverId} />;
}

function Mail({ hoverId }: { hoverId?: number }) {
  const s = useApp();
  const [rowMenu, setRowMenu] = useState<{ m: MessageSummary; ids: number[]; x: number; y: number } | null>(null);
  const folder = currentFolder(s);
  const density = (s.settings.list_density as Density | undefined) ?? "cozy";
  const searching = !!s.query.trim();
  const now = new Date();
  const priority = senderList(s.settings.priority_senders);
  const other = otherTab(s);
  // Newsletters or Notifications as a view of its own (frame 7).
  const view = kindView(s);
  useEffect(() => {
    const st = useApp.getState();
    // Unread mail seen on this visit keeps its row once read; leaving the tab or view forgets it.
    st.keepRows(other || view ? st.items.filter((m) => m.unread).map((m) => m.id) : null);
    if (!other && !view) return;
    void st.loadKinds(st.items.map((m) => m.id));
    if (other) void st.loadOtherGroups();
  }, [other, view, s.items]);
  // Another tab or view starts a new visit, whose read mail folds again.
  useEffect(() => () => useApp.getState().keepRows(null), [other, view]);
  // "Keep pinned messages at the top" off: pinned mail sits by date with the rest.
  const pinnedTop = s.settings.pinned_top !== "off";
  // Until the kinds are read (or when they cannot be), the Other tab is listed by date.
  const bySender = s.settings.group_by_sender !== "off";
  const list = view ? viewEntries(s.items, view, bySender, new Set(s.openSenders), now, s.pinned, pinnedTop, new Set(s.kept)) : kindsShown(s) ? otherEntries(s.items, s.kinds, s.settings.group_by_sender !== "off", new Set(s.openSenders), s.pinned, pinnedTop, new Set(s.kept)) : entries(s.items, s.pinned, now, searching, pinnedTop);
  // Every message the rows on screen stand for, folded ones included.
  const visible = drawnRows(s).flatMap((r) => r.ids);
  const bulk = s.checking || s.selected.length > 1;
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
  const open = (id: number, e: MouseEvent) => void s.selectMessage(id, e.shiftKey ? "range" : e.ctrlKey || e.metaKey ? "toggle" : "single");
  // An opened sender's line hangs under their row, which follows it in the list.
  const lines = new Map(list.flatMap((e) => (e.kind === "sender" && e.open ? [[e.message.id, e] as const] : [])));
  // The narrow list draws no day groups.
  const shown = screener ? list.filter((e, i) => e.kind !== "group" || i === 0) : list;
  const items: VirtualItem[] = shown.filter((e) => !(s.narrow && e.kind === "group") && !(e.kind === "sender" && e.open)).map((e) => {
    if (e.kind === "group" && screener) return { key: "g-screener", height: 32, render: () => <GroupLabel tall label="Waiting for you" note={people(s.screenedCount)} /> };
    if (e.kind === "group") return { key: `g-${e.firstId}`, height: e.ids ? 32 : 28, render: () => <GroupLabel tall={!!e.ids} label={e.label} icon={e.icon} note={view ? e.note : e.ids && groupNote(groupIds(e))} action={e.ids && { label: "Mark all read", onClick: () => void s.markMany(unreadOf(groupIds(e)), false) }} /> };
    const m = e.message;
    // A sender's row stands for the read mail folded under it.
    const fold = e.kind === "sender" ? e : lines.get(m.id);
    const these = e.kind === "sender" ? e.ids : [m.id];
    return {
      key: m.id,
      height: ROW_HEIGHT[density] + (fold ? 32 : 0),
      render: () => (
        <div draggable onDragStart={(ev) => ev.dataTransfer.setData("application/x-hankomail-ids", JSON.stringify(s.selected.length > 1 && s.selected.includes(m.id) ? s.selected : these))} onMouseEnter={() => s.prefetch(m.id)} onContextMenu={(ev) => (ev.preventDefault(), setRowMenu({ m, ids: these, x: ev.clientX, y: ev.clientY }))}>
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
            selected={bulk ? s.messageId === m.id : s.selected.includes(m.id) || s.messageId === m.id}
            checked={bulk && s.selected.includes(m.id)}
            hover={hoverId === m.id}
            density={density}
            onClick={(ev) => open(m.id, ev)}
            onCheck={() => s.checkMessage(these)}
            quick={screener ? undefined : {
              archive: () => void s.moveMessages(these, { role: "archive" }),
              remove: () => void s.deleteMessages(these),
              snooze: () => void s.snooze(these, Math.floor(now.getTime() / 1000) + 86400),
              flag: () => void s.setFlags(m.id, { flagged: !m.flagged }),
            }}
          />
          {fold && <FoldLine label={fold.fold} open={fold.open} onClick={() => s.toggleSender(fold.key)} />}
        </div>
      ),
    };
  });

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
          selectAll={{ checked: bulk && s.selected.length >= visible.length && visible.every((id) => s.selected.includes(id)), mixed: bulk, onChange: (all) => useApp.setState({ selected: all ? visible : [] }) }}
        >
          <HeaderTools />
        </ListHeader>
      )}
      {folder?.role === "inbox" && !searching && <ScreenerBar />}
      {rowMenu && <RowMenu m={rowMenu.m} ids={rowMenu.ids} at={rowMenu} onClose={() => setRowMenu(null)} />}
      {s.ready && list.length === 0 && !searching ? (
        <div className="flex p-4">
          <div className="h-[340px] w-full max-w-[389px]">
            <EmptyState {...card(STATES.inboxClear(), s.only !== "all" ? () => s.setOnly("all") : s.folderId !== -1 && folder?.role === "inbox" ? () => s.selectFolder(-1) : undefined)} />
          </div>
        </div>
      ) : (
        <VirtualRows items={items} label="Message list" onNearEnd={s.hasMore && folder && !searching ? () => s.loadMore() : undefined} scrollTo={s.jump && { key: s.jump.id, n: s.jump.n }} />
      )}
    </div>
  );
}
