import type { DragEvent, KeyboardEvent, ReactNode } from "react";
import { ALL_INBOXES, OUTBOX, useApp } from "../../state";
import { AccountRow } from "../../ui/AccountRow";
import { Button } from "../../ui/Button";
import type { IconName } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { NavItem } from "../../ui/NavItem";
import { Text } from "../../ui/Text";
import { SyncStatus } from "./SyncStatus";

// The folder navigation (redesign plan 6.2, Figma 7:186): 220 wide on the canvas, padding 16, gap 4.

const VIEWS: { id: number; icon: IconName; label: string; node: string }[] = [
  { id: ALL_INBOXES, icon: "inbox", label: "All inboxes", node: "7:197" },
  { id: -2, icon: "flag", label: "Flagged", node: "7:207" },
  { id: -3, icon: "clock", label: "Snoozed", node: "7:216" },
  { id: -4, icon: "send", label: "Sent", node: "7:226" },
  { id: -5, icon: "pencil", label: "Drafts", node: "7:236" },
  { id: -6, icon: "archive", label: "Archive", node: "7:246" },
  { id: -7, icon: "trash", label: "Trash", node: "7:257" },
];
const LABEL_NODES: Record<string, string> = { Projects: "7:304", Receipts: "7:313" };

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
        if (ids) (e.preventDefault(), onIds(ids));
      }}
    >
      {children}
    </div>
  );
}
const ACCOUNT_NODES = [
  { node: "7:278", avatar: "7:279", labels: "7:281", chevron: "7:284" },
  { node: "7:287", avatar: "7:288", labels: "7:290", chevron: "7:293" },
];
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
  const outbox = useApp((s) => s.outbox.length);
  const expanded: string[] = JSON.parse(useApp((s) => s.settings.nav_expanded) ?? "[]");
  const labels = useApp((s) => s.labels);
  const navLabels = labels.filter((l) => l.inNav).map((l) => l.name).sort((a, b) => a.localeCompare(b));
  const { selectFolder, selectLabel, compose, setDialog, setSetting, moveMessages, deleteMessages, addLabel } = useApp.getState();
  const unread = folders.filter((f) => f.role === "inbox").reduce((n, f) => n + f.unread, 0);
  const counts: Record<number, number> = { [ALL_INBOXES]: unread, [-3]: snoozed, [-5]: drafts };
  const toggle = (id: number) => {
    const key = String(id);
    void setSetting("nav_expanded", JSON.stringify(expanded.includes(key) ? expanded.filter((k) => k !== key) : [...expanded, key]));
  };
  return (
    <nav aria-label="Folders" onKeyDown={arrows} className="flex size-full flex-col gap-1 overflow-y-auto p-4">
      <Button variant="primary" size={44} iconStart="pencil" wide onClick={() => compose()} node="7:187">New message</Button>
      <span className="h-3 shrink-0" />
      {VIEWS.map((v) => {
        const item = <NavItem key={v.id} icon={v.icon} label={v.label} count={counts[v.id]} selected={folderId === v.id && !label} onClick={() => selectFolder(v.id)} node={v.node} />;
        // Rows dropped on Archive or Trash go there, from whichever account they belong to.
        if (v.id === -6) return <Drop key={v.id} onIds={(ids) => void moveMessages(ids, { role: "archive" })}>{item}</Drop>;
        if (v.id === -7) return <Drop key={v.id} onIds={(ids) => void deleteMessages(ids)}>{item}</Drop>;
        return item;
      })}
      {outbox > 0 && <NavItem icon="mail" label="Outbox" count={outbox} selected={folderId === OUTBOX} onClick={() => selectFolder(OUTBOX)} />}
      <div data-node="7:270" className="flex h-12 shrink-0 items-end gap-0 px-3 pb-2">
        <span className="flex-1"><Text variant="caption" tone="muted">ACCOUNTS</Text></span>
        <IconButton icon="plus" label="Add account" size={24} onClick={() => setDialog("add-account")} node="7:273" />
      </div>
      {accounts.map((a, i) => {
        const open = expanded.includes(String(a.id));
        const own = folders.filter((f) => f.accountId === a.id && f.role === "custom");
        return (
          <div key={a.id} className="flex flex-col gap-1">
            <AccountRow initials={providerOf(a.kind)[0]} name={a.displayName} provider={providerOf(a.kind)} expanded={open} tone={i === 0 ? "soft" : "avatar"} onToggle={() => toggle(a.id)} {...(ACCOUNT_NODES[i] ? { node: ACCOUNT_NODES[i].node, parts: ACCOUNT_NODES[i] } : {})} />
            {open &&
              own.map((f) => (
                <Drop key={f.id} onIds={(ids) => void moveMessages(ids, { folderId: f.id })}>
                  <NavItem icon="folder" label={f.name} count={f.unread} selected={folderId === f.id} onClick={() => selectFolder(f.id)} />
                </Drop>
              ))}
          </div>
        );
      })}
      <div data-node="7:296" className="flex h-11 shrink-0 items-end px-3 pb-1">
        <span className="flex-1"><Text variant="caption" tone="muted">LABELS</Text></span>
        <IconButton icon="plus" label="New label" size={24} onClick={() => setDialog("settings", "mail")} node="7:299" />
      </div>
      {navLabels.map((name) => (
        <Drop key={name} onIds={(ids) => void addLabel(ids, name)}>
          <NavItem icon="folder" label={name} selected={label === name} onClick={() => selectLabel(name)} node={LABEL_NODES[name]} />
        </Drop>
      ))}
      <span className="flex-1" />
      <SyncStatus />
    </nav>
  );
}

