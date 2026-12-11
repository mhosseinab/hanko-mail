import { useState, type RefObject } from "react";
import { snoozeChoices } from "../../lib/snooze";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Field } from "../../ui/Field";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";

// Snooze until (plan D23, Figma 31:3122): four times and "Pick a date and time…". The date and
// time picker has no design yet: a dialog with one date-and-time field (noted in the progress file).

const SNOOZE_NODES = { title: "31:3123", items: ["31:3125", "31:3136", "31:3145", "31:3154"], pick: "31:3164" };

interface SnoozeMenuProps {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  onSnooze: (until: number) => void;
  now?: Date;
  inline?: boolean;
  nodes?: boolean;
  /** "Snooze until" by default; the composer's "Send later". */
  title?: string;
  /** The verb on the date-and-time dialog's button. */
  verb?: string;
}

const local = (d: Date) => new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);

export function SnoozeMenu({ anchor, open, onClose, onSnooze, now = new Date(), inline, nodes, title = "Snooze until", verb = "Snooze" }: SnoozeMenuProps) {
  const [picking, setPicking] = useState(false);
  const [when, setWhen] = useState("");
  const n = nodes ? SNOOZE_NODES : undefined;
  const choose = (at: number) => (onClose(), onSnooze(at));
  const picked = when ? Math.floor(new Date(when).getTime() / 1000) : NaN;
  const valid = Number.isFinite(picked) && picked * 1000 > now.getTime();
  return (
    <>
      <Menu anchor={anchor} open={open} onClose={onClose} label={title} title={title} width={360} inline={inline} node={nodes ? "31:3122" : undefined} titleNode={n?.title}>
        {snoozeChoices(now).map((c, i) => (
          <MenuItem key={c.key} icon="clock" label={c.label} hint={c.hint} onSelect={() => choose(c.at)} node={n?.items[i]} />
        ))}
        <Divider />
        <MenuItem icon="plus" label="Pick a date and time…" onSelect={() => (onClose(), setWhen(local(new Date(now.getTime() + 86_400_000))), setPicking(true))} node={n?.pick} />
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
