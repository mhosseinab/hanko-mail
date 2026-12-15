import { useEffect, useRef } from "react";
import { addDays, wallClock } from "../../lib/calendar/dates";
import { eventTimes } from "../../lib/calendar/format";
import { calendarLocale, currentDay, useApp } from "../../state";
import { UpNextCard } from "../../patterns/UpNextCard";
import { Text } from "../../ui/Text";

/** The computer's time zone, which the views are drawn in. */
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** "Up next" over the month (frame 32): the next four events from now, whichever month is shown. */
export function UpNext() {
  const events = useApp((s) => s.upNext);
  const failed = useApp((s) => s.upNextFailed);
  const selected = useApp((s) => s.selectedEvent);
  const calendars = useApp((s) => s.calendars);
  const timeFormat = useApp((s) => s.settings.time_format);
  // Listed again when a calendar is shown or hidden. Opening the calendar, or a new list of
  // calendars, lists it already (openCalendar).
  const ids = calendars.map((c) => c.id).join(",");
  const shown = calendars.filter((c) => c.shown).map((c) => c.id).join(",");
  const last = useRef({ ids, shown });
  useEffect(() => {
    const before = last.current;
    last.current = { ids, shown };
    if (before.ids === ids && before.shown !== shown) void useApp.getState().loadUpNext();
  }, [ids, shown]);
  const locale = calendarLocale();
  const zone = systemZone();
  const today = currentDay();
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const dayName = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", timeZone: zone });
  return (
    <section aria-label="Up next" className="flex shrink-0 flex-col gap-2">
      <Text variant="caption" tone="muted" as="h3">UP NEXT</Text>
      {failed ? (
        <Text variant="small" tone="secondary">Up next could not be loaded</Text>
      ) : events.length === 0 ? (
        <Text variant="small" tone="secondary">Nothing coming up</Text>
      ) : (
        <ul className="grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-3">
          {events.map((e) => {
            const start = (e.startUtc as number) * 1000;
            const end = (e.endUtc ?? e.startUtc as number) * 1000;
            const day = wallClock(start, zone).day;
            const label = day === today ? "Today" : day === addDays(today, 1) ? "Tomorrow" : dayName.format(start);
            const calendar = calendars.find((c) => c.id === e.calendarId);
            const where = e.videoUrl ? " · Video call" : e.location ? ` · ${e.location}` : "";
            return <UpNextCard key={e.id} day={label} calendar={calendar?.name ?? ""} hue={calendar?.color ?? 0} title={e.title} when={eventTimes(start, end, locale, zone, hour12) + where} place={e.videoUrl ? "video" : e.location ? "location" : undefined}
              open={selected === e.id} onOpen={() => useApp.getState().selectEvent(e.id)} />;
          })}
        </ul>
      )}
    </section>
  );
}
