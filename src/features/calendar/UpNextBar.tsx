import { useEffect, useLayoutEffect, useRef } from "react";
import { addDays, wallClock } from "../../lib/calendar/dates";
import { calendarLocale, currentDay, useApp } from "../../state";
import { UpNextChip } from "../../patterns/UpNextChip";
import { IconButton } from "../../ui/IconButton";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";

/** At most three, and only those that fit whole in half the window; a first one too long for it is
 * cut with an ellipsis. */
const SHOWN = 3;

/** Shows the first chip, then each next one while the chips' natural widths fit in half the window. */
function fitChips(list: HTMLUListElement) {
  const items = [...list.children] as HTMLElement[];
  for (const item of items) Object.assign(item.style, { display: "", flexShrink: "0" });
  let used = 0;
  items.forEach((item, i) => {
    used += item.offsetWidth + (i ? 8 : 0);
    if (i > 0 && used > window.innerWidth / 2) item.style.display = "none";
  });
  for (const item of items) item.style.flexShrink = "";
}

/** The computer's time zone, which the views are drawn in. */
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;

/** The calendar's "Up next" over the mail (frames 38a-38c): the next events as chips, a + for a new
 * event, and Open calendar. Nothing when nothing is coming up or it could not be loaded (frame 38d):
 * the Calendar tab's + still adds an event. */
export function UpNextBar() {
  const events = useApp((s) => s.upNext);
  const failed = useApp((s) => s.upNextFailed);
  const calendars = useApp((s) => s.calendars);
  const timeFormat = useApp((s) => s.settings.time_format);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => void useApp.getState().openUpNext(), []);
  useLayoutEffect(() => {
    const fit = () => list.current && fitChips(list.current);
    fit();
    window.addEventListener("resize", fit);
    return () => window.removeEventListener("resize", fit);
  }, [events, calendars, timeFormat]);
  if (failed || events.length === 0) return null;
  const { setView, selectEvent, openNewEvent } = useApp.getState();
  const locale = calendarLocale();
  const zone = systemZone();
  const today = currentDay();
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const dayName = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", timeZone: zone });
  const clock = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit", hour12, timeZone: zone });
  const shown = events.slice(0, SHOWN);
  return (
    <section aria-label="Up next" className="flex shrink-0 items-center gap-2 py-2.5 pr-6">
      <Text variant="caption" tone="muted" as="h3">UP NEXT</Text>
      <ul ref={list} className="flex min-w-0 max-w-[50vw] items-center gap-2">
        {shown.map((e) => {
          const start = (e.startUtc as number) * 1000;
          const day = wallClock(start, zone).day;
          const label = day === today ? "Today" : day === addDays(today, 1) ? "Tomorrow" : dayName.format(start);
          const calendar = calendars.find((c) => c.id === e.calendarId);
          return <UpNextChip key={e.id} day={label} hue={calendar?.color ?? 0} time={clock.format(start)} title={e.title}
            where={e.videoUrl ? "Video call" : e.location} onOpen={() => (setView("calendar"), selectEvent(e.id))} />;
        })}
      </ul>
      <IconButton icon="plus" label="New event" outlined onClick={() => openNewEvent()} />
      <span className="min-w-0 flex-1" />
      <TextButton link label="Open calendar" onClick={() => setView("calendar")} />
    </section>
  );
}
