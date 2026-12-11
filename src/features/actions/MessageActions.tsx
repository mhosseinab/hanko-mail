import { useRef } from "react";
import { useApp } from "../../state";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { Divider } from "../../ui/Divider";
import type { MessageSummary } from "../../types";
import { LabelPicker } from "./LabelPicker";
import { MovePicker } from "./MovePicker";
import { SnoozeMenu } from "./SnoozeMenu";

// The reading pane's message actions (7:428): archive, delete, snooze, move and more. The pickers
// open from these buttons or from a row's context menu (the store's `picker`).

type ActionNodes = Partial<Record<"archive" | "trash" | "clock" | "folder" | "dots", string>>;

/** `narrow`: archive, delete and more at 44 (R02, 15:1819); snooze and move are in More. */
export function MessageActions({ m, nodes = {}, narrow }: { m: MessageSummary; nodes?: ActionNodes; narrow?: boolean }) {
  const s = useApp();
  const clock = useRef<HTMLSpanElement>(null);
  const folder = useRef<HTMLSpanElement>(null);
  const dots = useRef<HTMLSpanElement>(null);
  const close = () => s.setPicker(null);
  const ids = s.selected.length > 1 && s.selected.includes(m.id) ? s.selected : [m.id];
  const shown = [...s.items, ...s.pinned];
  const messages = ids.map((id) => (id === m.id ? m : shown.find((x) => x.id === id))).filter((x): x is MessageSummary => !!x);
  const run = (f: () => void) => () => (close(), f());
  const size = narrow ? 44 : 32;
  return (
    <>
      <IconButton icon="archive" label="Archive" size={size} onClick={() => void s.moveMessages(ids, { role: "archive" })} node={nodes.archive} />
      <IconButton icon="trash" label="Delete" size={size} onClick={() => void s.deleteMessages(ids)} node={nodes.trash} />
      {!narrow && (
        <>
          <span ref={clock} className="flex">
            <IconButton icon="clock" label="Snooze" onClick={() => s.setPicker("snooze")} node={nodes.clock} />
          </span>
          <span ref={folder} className="flex">
            <IconButton icon="folder" label="Move to" onClick={() => s.setPicker("move")} node={nodes.folder} />
          </span>
        </>
      )}
      <span ref={dots} className="flex">
        <IconButton icon="dots" label="More" size={size} onClick={() => s.setPicker("more")} node={nodes.dots} />
      </span>
      <SnoozeMenu anchor={narrow ? dots : clock} open={s.picker === "snooze"} onClose={close} onSnooze={(until) => ids.forEach((id) => void s.snooze(id, until))} />
      {s.picker === "move" && <MovePicker anchor={narrow ? dots : folder} open onClose={close} messages={messages} />}
      {s.picker === "label" && <LabelPicker anchor={dots} open onClose={close} messages={messages} />}
      <Menu anchor={dots} open={s.picker === "more"} onClose={close} label="More actions" width={280}>
        <MenuItem icon="mail" label={m.unread ? "Mark as read" : "Mark as unread"} onSelect={run(() => void s.markMany(ids, !m.unread))} />
        <MenuItem icon="flag" label={m.flagged ? "Remove flag" : "Flag"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { flagged: !m.flagged })))} />
        <MenuItem icon="star" label={m.pinned ? "Unpin" : "Pin to the top"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { pinned: !m.pinned })))} />
        {narrow && <MenuItem icon="clock" label="Snooze…" onSelect={() => s.setPicker("snooze")} />}
        {narrow && <MenuItem icon="folder" label="Move to…" onSelect={() => s.setPicker("move")} />}
        <MenuItem icon="folder" label="Label…" onSelect={() => s.setPicker("label")} />
        <Divider />
        <MenuItem icon="trash" label={`Delete all from ${m.fromName || m.fromAddress}`} onSelect={run(() => void s.sweep(m.id))} />
        <MenuItem icon="x" label="Block sender" onSelect={run(() => void s.blockSender(m.id, false))} />
        {narrow && s.detail?.id === m.id && s.detail.unsubscribe && <MenuItem icon="mail" label="Unsubscribe" onSelect={run(() => void s.unsubscribe())} />}
        <MenuItem icon="copy" label="View source" onSelect={run(() => s.showSource(m.id))} />
      </Menu>
    </>
  );
}
