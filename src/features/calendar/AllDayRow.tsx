import { addDays, type Day } from "../../lib/calendar/dates";
import { weekRowSegments } from "../../lib/calendar/layout";
import { EventChip } from "../../patterns/EventChip";
import { AllDayFrame, AllDaySlot } from "../../patterns/TimeFrame";
import type { CalendarEvent } from "../../types";

const utc = (day: Day) => Date.parse(`${day}T00:00:00Z`);

/** The all-day events of the days shown, as bars over the days they cover, in lanes. In day view the row is left out when
 * it would be empty. A bar that goes on after the last day says until when: "Lisbon · until Tue 15". */
export function AllDayRow({ days, events, locale, hue, calendarName, selected, onSelect }: {
  days: Day[]; events: CalendarEvent[]; locale: string; hue: (e: CalendarEvent) => number; calendarName: (e: CalendarEvent) => string; selected: number | null; onSelect: (id: number) => void;
}) {
  const until = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", timeZone: "UTC" });
  const bars = weekRowSegments(events.filter((e) => e.startDate !== null), days);
  // Day view leaves the row out on a day without all-day events (frame 35).
  if (days.length === 1 && bars.length === 0) return null;
  return (
    <AllDayFrame columns={days.length} weekends={days.map((d) => [0, 6].includes(new Date(utc(d)).getUTCDay()))}>
      {bars.map((bar) => {
        const e = bar.event;
        const title = bar.continuesAfter && e.endDate ? `${e.title} · until ${until.format(utc(addDays(e.endDate, -1)))}` : e.title;
        return (
          <AllDaySlot key={e.id} start={bar.startCol} span={bar.span} lane={bar.lane}>
            <EventChip hue={hue(e)} title={title} label={`${title}, all day, ${calendarName(e)}`} before={bar.continuesBefore} after={bar.continuesAfter}
              selected={selected === e.id} onClick={() => onSelect(e.id)} />
          </AllDaySlot>
        );
      })}
    </AllDayFrame>
  );
}
