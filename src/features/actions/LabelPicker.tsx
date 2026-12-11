import { useState, type RefObject } from "react";
import { useApp } from "../../state";
import { Picker } from "../../patterns/Picker";
import { Divider } from "../../ui/Divider";
import { LabelItem, MenuGroup, MenuItem, TallRows } from "../../ui/Menu";
import { Sheet } from "../../ui/Dialog";
import { Popover } from "../../ui/Popover";
import type { MessageSummary } from "../../types";
import { fuzzy } from "./fuzzy";

// Label as (plan D29, Figma 41:4121): tick labels on and off, the picker stays open; a name no
// label has yet offers "Create label", which makes it (E12) and puts it on the messages.

const N = { root: "41:4121", field: "41:4123", group: "41:4134", rows: ["41:4136", "41:4141", "41:4145", "41:4187", "41:4194"], create: "41:4126", note: "41:4149" };

interface LabelPickerProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  messages: MessageSummary[];
  inline?: boolean;
  nodes?: boolean;
  /** The text in the field to start with. */
  initialQuery?: string;
  /** The name offered for "Create label" while the field is empty (the frame's "Launch"). */
  suggestion?: string;
  /** The narrow frame R10's ids on the sheet and its scrim. */
  sheetNodes?: boolean;
}

export function LabelPicker({ anchor, open, onClose, messages, inline, nodes, initialQuery = "", suggestion, sheetNodes }: LabelPickerProps) {
  const s = useApp();
  const [query, setQuery] = useState(initialQuery);
  const n = nodes ? N : undefined;
  const ids = messages.map((m) => m.id);
  const carried = messages[0]?.categories ?? [];
  const labels = s.labels.filter((l) => fuzzy(query, l.name));
  const name = query.trim() || suggestion || "";
  const exists = s.labels.some((l) => l.name.toLowerCase() === name.toLowerCase());
  const toggle = (label: string) => {
    for (const m of messages) void s.setCategories(m.id, m.categories.includes(label) ? m.categories.filter((c) => c !== label) : [...m.categories, label]);
  };
  const create = () => {
    if (!name || exists) return;
    void s.createLabel(name, ids);
    setQuery("");
  };
  const picker = (
      <Picker label="Label as" placeholder="Search or create a label" query={query} onQuery={setQuery} onSubmit={() => (name && !exists ? create() : labels[0] && toggle(labels[0].name))} note="A message can have several labels. It stays in its folder." framed={false} parts={{ field: n?.field, note: n?.note }}>
        {labels.length > 0 && (
          <MenuGroup title="Labels" node={n?.group}>
            {labels.map((l, i) => (
              <LabelItem key={l.name} label={l.name} colour={l.colour} checked={carried.includes(l.name)} onToggle={() => toggle(l.name)} node={n?.rows[i]} />
            ))}
          </MenuGroup>
        )}
        {name && !exists && (
          <>
            <Divider />
            <MenuItem icon="plus" label={`Create label “${name}”`} hint="Enter" onSelect={create} node={n?.create} />
          </>
        )}
      </Picker>
  );
  // A narrow window shows the picker as a sheet from the bottom, rows 44 high (R10, 43:4683).
  if (s.narrow && !inline)
    return (
      <Sheet open={open} onClose={onClose} label="Label as" node={sheetNodes ? "43:4683" : undefined} scrimNode={sheetNodes ? "43:4682" : undefined}>
        <div className="flex flex-col px-2 pb-6 pt-2">
          <TallRows>{picker}</TallRows>
        </div>
      </Sheet>
    );
  return (
    <Popover anchor={anchor} open={open} onClose={onClose} label="Label as" role="dialog" width={400} inline={inline} node={n?.root}>
      {picker}
    </Popover>
  );
}
