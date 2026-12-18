import { useEffect, type DragEvent, type KeyboardEvent, type ReactNode } from "react";
import { ALL_INBOXES, allInboxes, OUTBOX, useApp } from "../../state";
import { ViewSwitch } from "../../patterns/ViewSwitch";
import { AccountRow } from "../../ui/AccountRow";
import { Button } from "../../ui/Button";
import type { IconName } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { NavItem } from "../../ui/NavItem";
import { Text } from "../../ui/Text";
import { SyncStatus } from "./SyncStatus";

// The folder navigation: 220 wide on the canvas, padding 16, gap 4.

const VIEWS: { id: number; icon: IconName; label: string }[] = [
  { id: -13, icon: "sun", label: "Today" },
  { id: ALL_INBOXES, icon: "inbox", label: "All inboxes" },
  { id: -9, icon: "user-star", label: "Priority" },
  { id: -2, icon: "flag", label: "Flagged" },
  { id: -3, icon: "clock", label: "Snoozed" },
  { id: -10, icon: "mail-question", label: "Follow up" },
  { id: -11, icon: "calendar-due", label: "Due" },
  { id: -12, icon: "door-enter", label: "Screener" },
  { id: -4, icon: "send", label: "Sent" },
  { id: -5, icon: "pencil", label: "Drafts" },
  { id: -6, icon: "archive", label: "Archive" },
  { id: -7, icon: "trash", label: "Trash" },
];

/** The views of one kind of mail, under All inboxes (frame 7). */
const KINDS: { id: number; icon: IconName; label: string }[] = [
  { id: -14, icon: "news", label: "Newsletters" },
  { id: -15, icon: "bell", label: "Notifications" },
];

/** Rows dragged from the list carry their ids (MessageList). */
const dragged = (e: DragEvent): number[] | null => {
  try {
    const ids: unknown = JSON.parse(e.dataTransfer.getData("application/x-hankomail-ids") || "null");
    return Array.isArray(ids) && ids.every((x) => typeof x === "number") ? ids : null;
  } catch {
    return null;
  }
};

/** A drop target for dragged rows. */
function Drop({ onIds, children }: { onIds: (ids: number[]) => void; children: ReactNode }) {
  return (
    <div
      className="flex flex-col"
      onDragOver={(e) => e.dataTransfer.types.includes("application/x-hankomail-ids") && e.preventDefault()}
      onDrop={(e) => {
        const ids = dragged(e);
        if (!ids) return;
        e.preventDefault();
        const key = e.dataTransfer.getData("application/x-hankomail-group");
        if (!key) return onIds(ids);
        // Hover data can be stale or incomplete. Validate the group at drop time.
        void useApp.getState().groupIds(key).then(current => {
          const visible = new Set(useApp.getState().dragIds(key));
          const targets = current.filter(id => visible.has(id));
          if (targets.length) onIds(targets);
        });
      }}
    >
      {children}
    </div>
  );
}
/** An account's folders as in Outlook: the standard ones in this order, then its own. */
const ROLE_ORDER = ["inbox", "junk", "drafts", "sent", "trash", "archive", "custom"];
const ROLE_ICON: Record<string, IconName> = { inbox: "inbox", junk: "alert-triangle", drafts: "pencil", sent: "send", trash: "trash", archive: "archive", custom: "folder" };

const providerOf = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");

/** Up and down move between the rows; enter opens the one with the focus (it is a button). */
function arrows(e: KeyboardEvent<HTMLElement>) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const rows = [...e.currentTarget.querySelectorAll<HTMLElement>("button")];
  const at = rows.indexOf(document.activeElement as HTMLElement);
  e.preventDefault();
  rows[Math.max(0, Math.min(rows.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
}

export function FolderNav() {
  const folders = useApp((s) => s.folders);
  const accounts = useApp((s) => s.accounts);
  const folderId = useApp((s) => s.folderId);
  const label = useApp((s) => s.label);
  const drafts = useApp((s) => s.drafts.length);
  const snoozed = useApp((s) => s.snoozedCount);
  const hasPriority = useApp((s) => (s.settings.priority_senders ?? "[]") !== "[]");
  const waiting = useApp((s) => s.followUpsWaiting);
  const due = useApp((s) => Object.keys(s.deadlines).length);
  const screened = useApp((s) => s.screenedCount);
  const shownItems = useApp((s) => s.items);
  const settings = useApp((s) => s.settings);
  const views = settings.kind_views !== "off";
  const kindCounts = useApp((s) => s.kindCounts);
  // Mail changed (a delete, a move, a sync): the counts are read again, deadlines too, since the
  // engine drops one with its message.
  useEffect(() => void (useApp.getState().loadFollowUpsWaiting(), useApp.getState().loadScreened(), useApp.getState().loadDeadlines(), useApp.getState().loadKindCounts()), [shownItems, views]);
  const outbox = useApp((s) => s.outbox.length);
  const expanded: string[] = JSON.parse(useApp((s) => s.settings.nav_expanded) ?? "[]");
  const labels = useApp((s) => s.labels);
  const navLabels = labels.filter((l) => l.inNav).map((l) => l.name).sort((a, b) => a.localeCompare(b));
  const { selectFolder, selectLabel, compose, setDialog, setSetting, moveAsking, deleteAsking, addLabel } = useApp.getState();
  const unread = allInboxes({ folders, kindCounts, settings }).unread;
  const counts: Record<number, number> = { [ALL_INBOXES]: unread, [-14]: kindCounts?.newsletter ?? 0, [-15]: kindCounts?.notice ?? 0, [-3]: snoozed, [-5]: drafts, [-10]: waiting, [-11]: due, [-12]: screened };
  const toggle = (id: number) => {
    const key = String(id);
    void setSetting("nav_expanded", JSON.stringify(expanded.includes(key) ? expanded.filter((k) => k !== key) : [...expanded, key]));
  };
  return (
    <nav aria-label="Folders" onKeyDown={arrows} className="size-full overflow-y-auto p-4">
      <div className="flex min-h-full flex-col gap-1">
      <ViewSwitch view="mail" onChange={useApp.getState().setView} onNewEvent={() => useApp.getState().openNewEvent()} />
      <Button variant="primary" size={44} iconStart="pencil" wide onClick={() => compose()}>New message</Button>
      <div className="flex h-9 shrink-0 items-end px-3 pb-1"><Text variant="caption" tone="muted">FAVORITES</Text></div>
      {VIEWS.filter((v) => (v.id !== -9 || hasPriority) && (v.id !== -10 || waiting > 0) && (v.id !== -11 || due > 0) && (v.id !== -12 || screened > 0)).map((v) => {
        const item = <NavItem key={v.id} icon={v.icon} label={v.label} count={counts[v.id]} selected={folderId === v.id && !label} onClick={() => selectFolder(v.id)} />;
        // Rows dropped on Archive or Trash go there, from whichever account they belong to.
        if (v.id === -6) return <Drop key={v.id} onIds={(ids) => void moveAsking(ids, { role: "archive" })}>{item}</Drop>;
        if (v.id === -7) return <Drop key={v.id} onIds={(ids) => void deleteAsking(ids)}>{item}</Drop>;
        // Newsletters and Notifications sit under All inboxes, when they are views of their own (frame 7).
        if (v.id === ALL_INBOXES && views) return (
          <div key={v.id} className="flex flex-col gap-1">
            {item}
            <div role="group" aria-label="Kinds of mail" className="flex flex-col gap-1 pl-4">
              {KINDS.map((k) => <NavItem key={k.id} sub icon={k.icon} label={k.label} count={counts[k.id]} selected={folderId === k.id && !label} onClick={() => selectFolder(k.id)} />)}
            </div>
          </div>
        );
        return item;
      })}
      {outbox > 0 && <NavItem icon="mail" label="Outbox" count={outbox} selected={folderId === OUTBOX} onClick={() => selectFolder(OUTBOX)} />}
      <div className="flex h-12 shrink-0 items-end gap-0 px-3 pb-2">
        <span className="flex-1"><Text variant="caption" tone="muted">ACCOUNTS</Text></span>
        <IconButton icon="plus" label="Add account" size={24} onClick={() => setDialog("add-account")} />
      </div>
      {accounts.map((a, i) => {
        const open = expanded.includes(String(a.id));
        const own = folders.filter((f) => f.accountId === a.id).sort((x, y) => ROLE_ORDER.indexOf(x.role) - ROLE_ORDER.indexOf(y.role));
        return (
          <div key={a.id} className="flex flex-col gap-1">
            <AccountRow initials={providerOf(a.kind)[0]} name={a.name} provider={providerOf(a.kind)} expanded={open} tone={i === 0 ? "soft" : "avatar"} onToggle={() => toggle(a.id)} />
            {open && (
              <div role="group" aria-label={a.name} className="flex flex-col gap-1 pl-4">
                {own.map((f) => (
                  <Drop key={f.id} onIds={(ids) => void moveAsking(ids, { folderId: f.id })}>
                    <NavItem icon={ROLE_ICON[f.role]} label={f.name} count={f.unread} selected={folderId === f.id} onClick={() => selectFolder(f.id)} />
                  </Drop>
                ))}
              </div>
            )}
          </div>
        );
      })}
      <div className="flex h-11 shrink-0 items-end px-3 pb-1">
        <span className="flex-1"><Text variant="caption" tone="muted">LABELS</Text></span>
        <IconButton icon="plus" label="New label" size={24} onClick={() => setDialog("settings", "mail")} />
      </div>
      {navLabels.map((name) => (
        <Drop key={name} onIds={(ids) => void addLabel(ids, name)}>
          <NavItem icon="folder" label={name} selected={label === name} onClick={() => selectLabel(name)} />
        </Drop>
      ))}
      <span className="flex-1" />
      <SyncStatus />
      </div>
    </nav>
  );
}

