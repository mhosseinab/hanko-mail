import { useState, type ReactNode, type RefObject } from "react";
import type { Placement } from "@floating-ui/dom";
import type { IconName } from "../../ui/Icon";
import { SET_ASIDE, snoozeChoices } from "../../lib/snooze";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Field } from "../../ui/Field";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";

// Snooze until: four times, "Pick a date and time…" and "Set aside" (no date). The date and
// time picker has no design yet: a dialog with one date-and-time field (noted in the progress file).

interface SnoozeMenuProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  onSnooze: (until: number) => void;
  now?: Date;
  inline?: boolean;
  /** "Snooze until" by default; the composer's "Send later". */
  title?: string;
  /** The verb on the date-and-time dialog's button. */
  verb?: string;
  /** Offer "Set aside" (no date); not for Send later. */
  setAside?: boolean;
  /** In place of the snooze times (the deadline menu's). */
  choices?: { key: string; label: string; hint: string; at: number; shown?: string }[];
  /** The choices' icon: a clock, unless said. */
  icon?: IconName;
  /** The last row's label; "Pick a date and time…" unless said. */
  pickLabel?: string;
  /** The current choice, ticked (the deadline already set). */
  selectedAt?: number;
  width?: number;
  placement?: Placement;
  /** More choices at the end, such as Send later's "Remind me if no reply". */
  extra?: ReactNode;
}

const local = (d: Date) => new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);

export function SnoozeMenu({ anchor, open, onClose, onSnooze, now = new Date(), inline, title = "Snooze until", verb = "Snooze", setAside = title === "Snooze until", extra, choices, icon = "clock", pickLabel = "Pick a date and time…", selectedAt, width = 338, placement }: SnoozeMenuProps) {
  const [picking, setPicking] = useState(false);
  const choose = (at: number) => (onClose(), onSnooze(at));
  return (
    <>
      <Menu anchor={anchor} open={open} onClose={onClose} label={title} title={title} width={width} inline={inline} placement={placement}>
        {(choices ?? snoozeChoices(now)).map((c) => (
          <MenuItem key={c.key} icon={icon} label={c.label} hint={"shown" in c && c.shown ? c.shown : c.hint} selected={selectedAt === c.at} onSelect={() => choose(c.at)} />
        ))}
        {!choices && <Divider />}
        <MenuItem icon="plus" label={pickLabel} onSelect={() => (onClose(), setPicking(true))} />
        {setAside && <Divider />}
        {setAside && <MenuItem icon="box" label="Set aside" hint="No date" onSelect={() => choose(SET_ASIDE)} />}
        {extra}
      </Menu>
      <PickDialog open={picking} onClose={() => setPicking(false)} title={title} verb={verb} now={now} onPick={onSnooze} />
    </>
  );
}

/** The date-and-time dialog behind "Pick a date…". */
export function PickDialog({ open, onClose, title, verb, now = new Date(), onPick }: { open: boolean; onClose: () => void; title: string; verb: string; now?: Date; onPick: (at: number) => void }) {
  const [when, setWhen] = useState("");
  const [was, setWas] = useState(false);
  if (open !== was) (setWas(open), open && setWhen(local(new Date(now.getTime() + 86_400_000))));
  const picked = when ? Math.floor(new Date(when).getTime() / 1000) : NaN;
  const valid = Number.isFinite(picked) && picked * 1000 > now.getTime();
  return (
    <Dialog open={open} onClose={onClose} label={title} width={400}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading">{title}</Text>
        <Field label="Date and time" type="datetime-local" value={when} onChange={setWhen} autoFocus error={when && !valid ? "Pick a time after now." : undefined} />
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!valid} onClick={() => (onClose(), onPick(picked))}>{verb}</Button>
        </div>
      </div>
    </Dialog>
  );
}
