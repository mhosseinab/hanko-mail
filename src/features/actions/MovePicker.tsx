import { useState, type RefObject } from "react";
import { useApp } from "../../state";
import { Picker } from "../../patterns/Picker";
import { Divider } from "../../ui/Divider";
import type { IconName } from "../../ui/Icon";
import { LabelItem, MenuGroup, MenuItem } from "../../ui/Menu";
import { Popover } from "../../ui/Popover";
import type { Folder, MessageSummary } from "../../types";
import { fuzzy } from "./fuzzy";

// Move to a folder (plan D24, Figma 31:3173): a folder moves the messages (with Undo); a label
// is added or taken off and the picker stays open.

const N = { root: "31:3173", field: "31:3175", groups: ["31:3182", "31:3213"], first: "31:3184", labels: "31:3234", labelRows: ["31:3236", "31:3243", "31:3247"], note: "31:3251" };
const ICONS: Partial<Record<Folder["role"], IconName>> = { inbox: "inbox", archive: "archive" };
const ORDER: Folder["role"][] = ["inbox", "custom", "archive"];

interface MovePickerProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  /** The messages to move; the first one's labels are shown ticked. */
  messages: MessageSummary[];
  inline?: boolean;
  nodes?: boolean;
  /** Draw this folder as the chosen row (the frame shows Receipts so). */
  highlight?: number;
}

export function MovePicker({ anchor, open, onClose, messages, inline, nodes, highlight }: MovePickerProps) {
  const s = useApp();
  const [query, setQuery] = useState("");
  const n = nodes ? N : undefined;
  const ids = messages.map((m) => m.id);
  const here = new Set(messages.map((m) => m.folderId));
  // An inbox is offered only in the messages' own account: mail goes back to its inbox, not to another account's.
  const accounts = new Set(messages.map((m) => m.accountId));
  const groups = s.accounts.map((a) => ({
    account: a,
    folders: s.folders
      .filter((f) => f.accountId === a.id && ORDER.includes(f.role) && (f.role !== "inbox" || accounts.has(a.id)) && fuzzy(query, f.name))
      .sort((x, y) => ORDER.indexOf(x.role) - ORDER.indexOf(y.role)),
  })).filter((g) => g.folders.length > 0);
  // Three labels until something is typed (the design's list); the label picker (L) shows them all.
  const labels = s.labels.filter((l) => fuzzy(query, l.name)).slice(0, query.trim() ? undefined : 3);
  const carried = messages[0]?.categories ?? [];
  const move = (f: Folder) => {
    onClose();
    void s.moveMessages(ids, { folderId: f.id });
  };
  const toggle = (name: string) => {
    for (const m of messages) void s.setCategories(m.id, m.categories.includes(name) ? m.categories.filter((c) => c !== name) : [...m.categories, name]);
  };
  const first = groups[0]?.folders.find((f) => !here.has(f.id));
  return (
    <Popover anchor={anchor} open={open} onClose={onClose} label="Move to" role="dialog" width={400} inline={inline} node={n?.root}>
      <Picker label="Move to" placeholder="Search folders and labels" query={query} onQuery={setQuery} onSubmit={() => first && move(first)} note="A label is added to the message. It stays in its folder." framed={false} parts={{ field: n?.field, note: n?.note }}>
        {groups.map((g, gi) => (
          <MenuGroup key={g.account.id} title={`${g.account.displayName} · ${provider(g.account.kind)}`} node={n?.groups[gi]}>
            {g.folders.map((f, fi) => (
              <MenuItem key={f.id} icon={ICONS[f.role] ?? "folder"} label={f.name} hint={here.has(f.id) ? "Current" : undefined} selected={highlight === f.id} onSelect={() => !here.has(f.id) && move(f)} node={gi === 0 && fi === 0 ? n?.first : undefined} />
            ))}
          </MenuGroup>
        ))}
        {labels.length > 0 && (
          <>
            <Divider />
            <MenuGroup title="Labels" node={n?.labels}>
              {labels.map((l, i) => (
                <LabelItem key={l.name} label={l.name} colour={l.colour} checked={carried.includes(l.name)} onToggle={() => toggle(l.name)} node={n?.labelRows[i]} />
              ))}
            </MenuGroup>
          </>
        )}
      </Picker>
    </Popover>
  );
}

const provider = (kind: string) => (kind === "gmail" ? "Gmail" : kind === "outlook" ? "Microsoft" : "Email");
