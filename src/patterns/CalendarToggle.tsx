import { CalendarCheckbox } from "../ui/CalendarCheckbox";

interface CalendarRow {
  id: number;
  name: string;
  color: number;
  shown: boolean;
}

/** An account's calendars under its name ("Personal · Gmail"), each with a tick box in its colour
 * that shows or hides its events. */
export function CalendarToggle({ account, calendars, onShown }: { account: string; calendars: CalendarRow[]; onShown: (id: number, shown: boolean) => void }) {
  return (
    <div role="group" aria-label={account} className="flex flex-col gap-0.5">
      <span className="flex h-7 items-end px-2 pb-1 text-small text-secondary">{account}</span>
      {calendars.map((c) => <CalendarCheckbox key={c.id} label={c.name} hue={c.color} checked={c.shown} onChange={(on) => onShown(c.id, on)} />)}
    </div>
  );
}
