import type { Day } from "../../lib/calendar/dates";
import { coveredMinutes, daySegments } from "../../lib/calendar/layout";
import { useApp } from "../../state";
import { TimeGrid } from "./TimeGrid";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "5 events · 3 hours busy": the day's timed events, cancelled ones left out, and the time the busy
 * ones among them take together (overlaps once; an event marked free is not busy time). */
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
  const segments = daySegments(events.filter((e) => e.status !== "cancelled"), anchor, zone);
  const busy = coveredMinutes(segments.filter((s) => s.event.busy !== false));
  return <TimeGrid days={[anchor]} summary={summary(segments.length, busy)} />;
}
