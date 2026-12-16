import { useState, type ReactNode, type RefObject } from "react";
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
  choices?: { key: string; label: string; hint: string; at: number }[];
  /** More choices at the end, such as Send later's "Remind me if no reply". */
  extra?: ReactNode;
}

const local = (d: Date) => new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);

export function SnoozeMenu({ anchor, open, onClose, onSnooze, now = new Date(), inline, title = "Snooze until", verb = "Snooze", setAside = title === "Snooze until", extra, choices }: SnoozeMenuProps) {
  const [picking, setPicking] = useState(false);
  const [when, setWhen] = useState("");
  const choose = (at: number) => (onClose(), onSnooze(at));
  const picked = when ? Math.floor(new Date(when).getTime() / 1000) : NaN;
  const valid = Number.isFinite(picked) && picked * 1000 > now.getTime();
  return (
    <>
      <Menu anchor={anchor} open={open} onClose={onClose} label={title} title={title} width={338} inline={inline}>
        {(choices ?? snoozeChoices(now)).map((c) => (
          <MenuItem key={c.key} icon={choices ? "calendar-due" : "clock"} label={c.label} hint={c.hint} onSelect={() => choose(c.at)} />
        ))}
        <Divider />
        <MenuItem icon="plus" label="Pick a date and time…" onSelect={() => (onClose(), setWhen(local(new Date(now.getTime() + 86_400_000))), setPicking(true))} />
        {setAside && <Divider />}
        {setAside && <MenuItem icon="box" label="Set aside" hint="No date" onSelect={() => choose(SET_ASIDE)} />}
        {extra}
      </Menu>
      <Dialog open={picking} onClose={() => setPicking(false)} label={title} width={400}>
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading">{title}</Text>
          <Field label="Date and time" type="datetime-local" value={when} onChange={setWhen} autoFocus error={when && !valid ? "Pick a time after now." : undefined} />
          <div className="flex justify-end gap-2">
            <Button onClick={() => setPicking(false)}>Cancel</Button>
            <Button variant="primary" disabled={!valid} onClick={() => (setPicking(false), onSnooze(picked))}>{verb}</Button>
          </div>
        </div>
      </Dialog>
    </>
  );
}
