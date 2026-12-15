import type { EventForm } from "../../lib/calendar/draft";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Select } from "../../ui/Select";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "No reminder", "At the start", "10 minutes before", "1 hour before", "1 day before". */
function reminderLabel(minutes: number | null): string {
  if (minutes === null) return "No reminder";
  if (minutes <= 0) return "At the start";
  if (minutes % 1440 === 0) return `${plural(minutes / 1440, "day")} before`;
  if (minutes % 60 === 0) return `${plural(minutes / 60, "hour")} before`;
  return `${plural(minutes, "minute")} before`;
}
const REMINDERS = [null, 0, 5, 10, 15, 30, 60, 1440];

/** The dialog's toolbar (frame 37): Save, Busy or Free, the reminder and Private; Close at the end. */
export function EventToolbar({ form, onChange, onSave, onClose }: {
  form: EventForm; onChange: (f: EventForm) => void; onSave: () => void; onClose: () => void;
}) {
  const priv = form.visibility === "private";
  return (
    <div role="toolbar" aria-label="Event" className="flex h-16 shrink-0 items-center gap-2 px-4">
      <Button variant="primary" iconStart="check" onClick={onSave}>Save</Button>
      <div className="w-28 shrink-0">
        <Select label="Show as" hideLabel value={form.busy ? "busy" : "free"} options={[{ value: "busy", label: "Busy" }, { value: "free", label: "Free" }]}
          onChange={(v) => onChange({ ...form, busy: v === "busy" })} />
      </div>
      <div className="w-48 shrink-0">
        <Select label="Reminder" hideLabel value={String(form.reminderMinutes)} onChange={(v) => onChange({ ...form, reminderMinutes: v === "null" ? null : Number(v) })}
          options={[...new Set([...REMINDERS, form.reminderMinutes])].map((m) => ({ value: String(m), label: reminderLabel(m) }))} />
      </div>
      <Button iconStart="lock" pressed={priv} onClick={() => onChange({ ...form, visibility: priv ? "default" : "private" })}>Private</Button>
      <span className="flex-1" />
      <IconButton outlined icon="x" label="Close" onClick={onClose} />
    </div>
  );
}
