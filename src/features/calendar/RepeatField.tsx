import { repeatOptions, type EventForm } from "../../lib/calendar/draft";
import { Icon } from "../../ui/Icon";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";
import type { Repeat } from "../../types";

/** How the event repeats: the presets named from its start day. A repeating event being changed
 * keeps its rule, which the app does not know, so the row only says that it repeats. */
export function RepeatField({ form, locale, onChange }: { form: EventForm; locale: string; onChange: (repeat: Repeat) => void }) {
  return (
    <div className="flex min-h-8 items-center gap-2">
      <Icon name="repeat" size={16} tone="secondary" />
      {form.repeat === null
        ? <Text variant="small" tone="secondary">The series keeps how it repeats</Text>
        : <div className="w-64"><Select label="Repeat" hideLabel value={form.repeat} options={repeatOptions(form.start.day, locale)} onChange={onChange} /></div>}
    </div>
  );
}
