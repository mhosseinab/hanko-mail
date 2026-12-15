import type { Day } from "../../lib/calendar/dates";
import { coveredMinutes, dayEvents, daySegments } from "../../lib/calendar/layout";
import { useApp } from "../../state";
import { TimeGrid } from "./TimeGrid";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "5 events · 3 hours busy": the day's events, all-day ones too, cancelled ones left out, and the time
 * the busy timed ones among them take together (overlaps once; an event marked free is not busy time). */
function summary(count: number, busy: number): string {
  if (count === 0) return "No events";
  const hours = Math.floor(busy / 60);
  const minutes = busy % 60;
  const time = [hours ? plural(hours, "hour") : "", minutes ? plural(minutes, "minute") : ""].filter(Boolean).join(" ");
  return time ? `${plural(count, "event")} · ${time} busy` : plural(count, "event");
}

/** One day (frame 35): the time grid of `anchor`, with the day's summary in its head. */
export function DayView({ anchor }: { anchor: Day }) {
  const events = useApp((s) => s.calendarEvents);
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const live = events.filter((e) => e.status !== "cancelled");
  const busy = coveredMinutes(daySegments(live, anchor, zone).filter((s) => s.event.busy !== false));
  return (
    <div className="h-full min-h-0">
      <TimeGrid days={[anchor]} summary={summary(dayEvents(live, anchor, zone).length, busy)} />
    </div>
  );
}
