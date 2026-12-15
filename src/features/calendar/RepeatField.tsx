import { repeatOptions, type EventForm } from "../../lib/calendar/draft";
import { DetailRow } from "../../patterns/DetailRow";
import { Select } from "../../ui/Select";
import type { Repeat } from "../../types";

/** How the event repeats: the presets named from its start day. A repeating event being changed
 * keeps its rule, which the app does not know, so the row only says that it repeats. */
export function RepeatField({ form, locale, onChange }: { form: EventForm; locale: string; onChange: (repeat: Repeat) => void }) {
  if (form.repeat === null) return <DetailRow icon="repeat" title="Repeats" detail="The series keeps how it repeats" />;
  return (
    <DetailRow icon="repeat">
      <Select label="Repeat" hideLabel value={form.repeat} options={repeatOptions(form.start.day, locale)} onChange={onChange} />
    </DetailRow>
  );
}
