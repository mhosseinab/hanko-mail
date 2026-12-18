import { useRef, useState } from "react";
import { useApp } from "../../state";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { Divider } from "../../ui/Divider";
import type { MessageSummary } from "../../types";
import { LabelPicker } from "./LabelPicker";
import { MovePicker } from "./MovePicker";
import { SnoozeMenu } from "./SnoozeMenu";
import { matchesSender, senderList } from "../../lib/senders";
import { deadlineChoices } from "../../lib/deadline";
import { SendToMenu } from "../sendto/SendToMenu";
import { SendToPlaces } from "../settings/SendToPlaces";

// The reading pane's message actions: not junk (in Junk), archive, delete, snooze, move and more. The pickers
// open from these buttons or from a row's context menu (the store's `picker`).

/** `narrow`: archive, delete and more at 44; snooze and move are in More. */
export function MessageActions({ m, narrow }: { m: MessageSummary; narrow?: boolean }) {
  const s = useApp();
  const clock = useRef<HTMLSpanElement>(null);
  const folder = useRef<HTMLSpanElement>(null);
  const dots = useRef<HTMLSpanElement>(null);
  const deadlineItem = useRef<HTMLSpanElement>(null);
  // "Set a deadline" opens Due by beside the More menu, which stays open (frame 6a).
  const [due, setDue] = useState(false);
  const [adding, setAdding] = useState(false);
  const close = () => (setDue(false), s.setPicker(null));
  // A picker opened from a row's menu acts on that row's messages.
  const ids = s.picker && s.pickerIds?.includes(m.id) ? s.pickerIds : s.selected.length > 1 && s.selected.includes(m.id) ? s.selected : [m.id];
  const shown = [...s.items, ...s.pinned];
  const messages = ids.map((id) => (id === m.id ? m : shown.find((x) => x.id === id))).filter((x): x is MessageSummary => !!x);
  const run = (f: () => void) => () => (close(), f());
  const size = narrow ? 44 : 32;
  const junk = s.folders.find((f) => f.id === m.folderId)?.role === "junk";
  const mine = s.accounts.some((a) => a.address.toLowerCase() === m.fromAddress.toLowerCase());
  return (
    <>
      {junk && <IconButton icon="inbox" label="Not junk" size={size} onClick={() => void s.moveAsking(ids, { role: "inbox" })} />}
      <IconButton icon="archive" label="Archive" size={size} onClick={() => void s.moveAsking(ids, { role: "archive" })} />
      <IconButton icon="trash" label="Delete" size={size} onClick={() => void s.deleteAsking(ids)} />
      {!narrow && (
        <>
          <span ref={clock} className="flex">
            <IconButton icon="clock" label="Snooze" onClick={() => s.setPicker("snooze")} />
          </span>
          <span ref={folder} className="flex">
            <IconButton icon="folder" label="Move to" onClick={() => s.setPicker("move")} />
          </span>
        </>
      )}
      <span ref={dots} className="flex">
        <IconButton icon="dots" label="More" size={size} onClick={() => s.setPicker("more")} />
      </span>
      <SnoozeMenu anchor={narrow ? dots : clock} open={s.picker === "snooze"} onClose={close} onSnooze={(until) => void s.snooze(ids, until)} />
      <SnoozeMenu anchor={dots} open={s.picker === "followup"} onClose={close} onSnooze={(at) => void s.setFollowUp(m.id, at)} title="Remind me if no reply by" verb="Remind" setAside={false} />
      {(["deadline", "more"] as const).map((from) => (
        <SnoozeMenu key={from} anchor={from === "more" ? deadlineItem : dots} placement={from === "more" ? "right-start" : undefined} width={300}
          open={from === "more" ? s.picker === "more" && due : s.picker === "deadline"} onClose={from === "more" ? () => setDue(false) : close}
          onSnooze={(at) => (close(), void s.setDeadline(ids, at))} title="Due by" verb="Set" setAside={false} choices={deadlineChoices(new Date())}
          icon="calendar" pickLabel="Pick a date…" selectedAt={s.deadlines[m.id]}
          extra={s.deadlines[m.id] && <><Divider /><MenuItem icon="x" label="Remove the deadline" onSelect={run(() => void s.setDeadline(ids, null))} /></>} />
      ))}
      {s.picker === "move" && <MovePicker anchor={narrow ? dots : folder} open onClose={close} messages={messages} moving={ids} />}
      {s.picker === "label" && <LabelPicker anchor={dots} open onClose={close} messages={messages} />}
      <Menu anchor={dots} open={s.picker === "more" || s.picker === "sendto"} onClose={close} label="More actions" width={280}>
        <MenuItem icon="mail" label={m.unread ? "Mark as read" : "Mark as unread"} onSelect={run(() => void s.markMany(ids, !m.unread))} />
        <MenuItem icon="flag" label={m.flagged ? "Remove flag" : "Flag"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { flagged: !m.flagged })))} />
        <MenuItem icon="star" label={m.pinned ? "Unpin" : "Pin to the top"} onSelect={run(() => ids.forEach((id) => void s.setFlags(id, { pinned: !m.pinned })))} />
        <MenuItem icon="user-star" label={matchesSender(senderList(s.settings.priority_senders), m.fromAddress) ? "Remove from priority senders" : "Mark as priority sender"} onSelect={run(() => void s.togglePriority(m.fromAddress))} />
        <span ref={deadlineItem} className="flex flex-col">
          <MenuItem icon="hourglass" label={s.deadlines[m.id] ? "Change the deadline" : "Set a deadline"} submenu={due ? "open" : "closed"} onSelect={() => setDue(!due)} />
        </span>
        {mine && <MenuItem icon="bell-ringing" label="Remind me if no reply…" onSelect={() => s.setPicker("followup")} />}
        {m.snoozedUntil !== null && <MenuItem icon="clock" label="Bring back now" onSelect={run(() => void s.wake(ids))} />}
        {narrow && <MenuItem icon="clock" label="Snooze…" onSelect={() => s.setPicker("snooze")} />}
        {narrow && <MenuItem icon="folder" label="Move to…" onSelect={() => s.setPicker("move")} />}
        <MenuItem icon="folder" label="Label…" onSelect={() => s.setPicker("label")} />
        <SendToMenu messageId={m.id} onAdd={() => setAdding(true)} />
        <Divider />
        <MenuItem icon="trash" label={`Delete all from ${m.fromName || m.fromAddress}`} onSelect={run(() => void s.sweepAsking(m.id))} />
        <MenuItem icon="x" label="Block sender" onSelect={run(() => void s.blockSender(m.id, false))} />
        {narrow && s.detail?.id === m.id && s.detail.unsubscribe && <MenuItem icon="mail" label="Unsubscribe" onSelect={run(() => void s.unsubscribe())} />}
        <MenuItem icon="copy" label="View source" onSelect={run(() => s.showSource(m.id))} />
      </Menu>
      <SendToPlaces open={adding} onClose={() => setAdding(false)} />
    </>
  );
}
