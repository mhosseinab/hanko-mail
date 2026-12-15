import { addDays, type Day } from "../../lib/calendar/dates";
import { dayLabel, eventTimes } from "../../lib/calendar/format";
import { dayEvents } from "../../lib/calendar/layout";
import { calendarLocale, calendarRange, currentDay, useApp } from "../../state";
import { EventChip } from "../../patterns/EventChip";
import { GroupLabel } from "../../patterns/GroupLabel";
import { ListHeader } from "../../patterns/ListHeader";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";
import type { CalendarEvent } from "../../types";

/** The computer's time zone, which the views are drawn in. */
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
const utc = (day: Day) => Date.parse(`${day}T00:00:00Z`);

/**
 * The agenda: the events of the listed days (30 from the anchor, 30 more for each "Load more"),
 * grouped by day under the mail list's group labels, all-day events first. Days without events are
 * left out. A row shows the time (with both dates for an event over several days) or "All day", the
 * event in its calendar's colour, and the place. Cancelled events are listed but not counted.
 */
export function AgendaView({ anchor }: { anchor: Day }) {
  const events = useApp((s) => s.calendarEvents);
  const calendars = useApp((s) => s.calendars);
  const status = useApp((s) => s.calendarStatus);
  const selected = useApp((s) => s.selectedEvent);
  const agendaDays = useApp((s) => s.agendaDays);
  const timeFormat = useApp((s) => s.settings.time_format);
  const narrow = useApp((s) => s.narrow);
  const { selectEvent, loadMoreAgenda, retryCalendar } = useApp.getState();
  const locale = calendarLocale();
  const zone = systemZone();
  const today = currentDay();
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const heading = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" });
  const days = calendarRange("agenda", anchor, locale, agendaDays).days
    .map((day) => ({ day, events: dayEvents(events, day, zone) }))
    .filter((d) => d.events.length > 0);
  // Cancelled events are listed but not counted, as in the day view.
  const count = new Set(days.flatMap((d) => d.events.filter((e) => e.status !== "cancelled").map((e) => e.id))).size;
  const loading = status === "loading";

  const row = (day: Day, e: CalendarEvent) => {
    const calendar = calendars.find((c) => c.id === e.calendarId);
    const time = e.startUtc === null ? "All day" : eventTimes(e.startUtc * 1000, (e.endUtc ?? e.startUtc) * 1000, locale, zone, hour12);
    const label = [e.title, time, calendar?.name, e.location].filter(Boolean).join(", ");
    const chip = <EventChip hue={calendar?.color ?? 0} title={e.title} label={label} selected={selected === e.id} onClick={() => selectEvent(e.id)} />;
    const place = e.location && <Text variant="small" tone="secondary" truncate>{e.location}</Text>;
    // A narrow window puts the place on a line of its own under the title, so it can be read.
    return narrow ? (
      <div key={`${day}-${e.id}`} role="listitem" className="flex items-start gap-3 px-4 py-2">
        <span className="flex w-24 shrink-0"><Text variant="small" tone="secondary">{time}</Text></span>
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">{chip}{place}</span>
      </div>
    ) : (
      <div key={`${day}-${e.id}`} role="listitem" className="flex min-h-9 items-center gap-3 px-4">
        <span className="flex w-32 shrink-0"><Text variant="small" tone="secondary">{time}</Text></span>
        <span className="flex min-w-[min(50%,480px)] max-w-[480px] flex-1">{chip}</span>
        {place && <span className="flex min-w-0 max-w-[40%] shrink">{place}</span>}
      </div>
    );
  };

  return (
    <div className="flex min-h-full flex-col gap-2">
      {status === "error" && <Banner tone="danger" title="Events could not be loaded" text="The calendar shows what it last had." action={{ label: "Retry", onClick: retryCalendar }} />}
      <ListHeader title="Agenda" filters={[]} filter="" onFilter={() => {}}>
        <Text variant="small" tone="secondary">{`${count} ${count === 1 ? "event" : "events"}`}</Text>
      </ListHeader>
      {days.map(({ day, events: list }) => {
        const when = day === today ? "Today · " : day === addDays(today, 1) ? "Tomorrow · " : "";
        return (
          <section key={day} role="group" aria-label={dayLabel(day, locale)} className="flex flex-col">
            <GroupLabel label={when + heading.format(utc(day))} />
            <div role="list" className="flex flex-col">{list.map((e) => row(day, e))}</div>
          </section>
        );
      })}
      {days.length === 0 && !loading && (
        <div className="flex h-[42px] items-center px-4">
          <Text variant="small" tone="secondary">{`No events in the next ${agendaDays} days`}</Text>
        </div>
      )}
      <div className="flex px-4 pt-2">
        <Button disabled={loading} onClick={() => void loadMoreAgenda()}>Load more</Button>
      </div>
    </div>
  );
}
