import { useEffect, useRef, useState } from "react";
import { addDays, firstDayOfWeek, monthWeeks, wallClock, type Day } from "../../lib/calendar/dates";
import { dayLabel, moreLabel } from "../../lib/calendar/format";
import { daySegments, overflow, weekRowSegments } from "../../lib/calendar/layout";
import { calendarLocale, currentDay, useApp } from "../../state";
import { EventChip } from "../../patterns/EventChip";
import { MonthCell, MonthFrame, MonthWeek } from "../../patterns/MonthCell";
import { Banner } from "../../ui/Banner";
import { DateBadge } from "../../ui/DateBadge";
import type { CalendarEvent } from "../../types";
import { UpNext } from "./UpNext";

/** The computer's time zone, which the views are drawn in. */
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
const utc = (day: Day) => Date.parse(`${day}T00:00:00Z`);
/** A cell's padding and date number around its lines, and one line (18 high, 2 apart), in px. */
const CELL_TOP = 38;
const LINE = 20;
/** The lines a cell has room for before it is measured. */
const FIRST_LINES = 4;

/** How many lines of events a week row of `height` px holds. */
const linesFor = (height: number) => Math.max(1, Math.floor((height - CELL_TOP) / LINE));

/** The month (frame 32): "Up next" over a grid of 5 or 6 weeks. A click on a day, its date or
 * "+N more" opens it in day view; a click on an event selects it and shows its details beside it.
 * The arrow keys move between the dates, into the month before or after at an edge, and Enter opens
 * one. Only the focused day's events and "+N more" are Tab stops. */
export function MonthView({ anchor }: { anchor: Day }) {
  const events = useApp((s) => s.calendarEvents);
  const calendars = useApp((s) => s.calendars);
  const status = useApp((s) => s.calendarStatus);
  const selected = useApp((s) => s.selectedEvent);
  const timeFormat = useApp((s) => s.settings.time_format);
  const { showDay, setCalendarMode, selectEvent, retryCalendar, openNewEvent } = useApp.getState();
  const locale = calendarLocale();
  const zone = systemZone();
  const weeks = monthWeeks(anchor, firstDayOfWeek(locale));
  const days = weeks.flat();
  const today = currentDay();

  // One date is a Tab stop: the shown day, then the one the arrows moved to.
  const [focused, setFocused] = useState(anchor);
  useEffect(() => setFocused(anchor), [anchor]);
  const current = days.includes(focused) ? focused : anchor;
  const grid = useRef<HTMLDivElement>(null);
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    grid.current?.querySelector<HTMLElement>("button[tabindex='0']")?.focus();
  }, [current]);
  // Past the grid's first or last day, the arrows go on into the month before or after.
  const move = (from: Day, by: number) => {
    const to = addDays(from, by);
    moved.current = true;
    setFocused(to);
    if (!days.includes(to)) showDay(to);
  };

  // The lines a cell has room for follow the window's height.
  const [lines, setLines] = useState(FIRST_LINES);
  useEffect(() => {
    const cell = grid.current?.querySelector("[role=gridcell]");
    if (!cell) return;
    const watch = new ResizeObserver(() => setLines(linesFor(cell.getBoundingClientRect().height)));
    watch.observe(cell);
    return () => watch.disconnect();
  }, [weeks[0][0]]);

  const openDay = (day: Day) => {
    showDay(day);
    setCalendarMode("day");
  };
  // A click on a day's empty space starts a new event that day, at the next whole hour.
  const newOn = (day: Day) => openNewEvent({ start: { day, minutes: wallClock(Math.ceil(Date.now() / 3_600_000) * 3_600_000, zone).minutes } });
  const calendar = (e: CalendarEvent) => calendars.find((c) => c.id === e.calendarId);
  const hue = (e: CalendarEvent) => calendar(e)?.color ?? 0;
  // A chip's colour says its calendar; its name says it to assistive tech.
  const named = (e: CalendarEvent, ...parts: string[]) => [e.title, ...parts, calendar(e)?.name ?? "Calendar"].join(", ");
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: zone, hour12 });
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" });
  const short = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", timeZone: "UTC" });
  const dayMonth = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", timeZone: "UTC" });
  const month = anchor.slice(0, 7);
  const title = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }).format(utc(anchor));
  const allDay = events.filter((e) => e.startDate !== null);
  const loading = status === "loading";

  return (
    <div className="flex min-h-full flex-col gap-4">
      <UpNext />
      {status === "error" && <Banner tone="danger" title="Events could not be loaded" text="The calendar shows what it last had." action={{ label: "Retry", onClick: retryCalendar }} />}
      <div ref={grid} className="flex min-h-0 flex-1 flex-col">
        <MonthFrame label={title} weekdays={weeks[0].map((d) => weekday.format(utc(d)))} busy={loading}>
          {weeks.map((week) => {
            const bars = weekRowSegments(allDay, week);
            const laneCount = bars.reduce((n, b) => Math.max(n, b.lane + 1), 0);
            const lanesShown = laneCount < lines ? laneCount : lines - 1;
            return (
              <MonthWeek key={week[0]}>
                {week.map((day, col) => {
                  const outside = day.slice(0, 7) !== month;
                  const slots = lines - lanesShown;
                  const hidden = bars.filter((b) => b.lane >= lanesShown && b.startCol <= col && col < b.startCol + b.span).length;
                  const timed = daySegments(events, day, zone);
                  const fit = hidden ? { shown: Math.min(timed.length, slots - 1) } : overflow(timed.length, slots);
                  const more = hidden + timed.length - fit.shown;
                  const lanes = Array.from({ length: lanesShown }, (_, lane) => {
                    const bar = bars.find((b) => b.lane === lane && b.startCol === col);
                    return bar ? (
                      <EventChip hue={hue(bar.event)} title={bar.event.title} label={named(bar.event, "all day")} span={bar.span} muted={outside}
                        before={bar.continuesBefore} after={bar.continuesAfter} selected={selected === bar.event.id} focusable={day === current} onClick={() => selectEvent(bar.event.id)} />
                    ) : null;
                  });
                  const chips = timed.slice(0, fit.shown).map(({ event: e }) => {
                    const start = (e.startUtc as number) * 1000;
                    const time = wallClock(start, zone).day === day ? clock.format(start) : undefined;
                    return <EventChip hue={hue(e)} title={e.title} time={time} label={time ? named(e, time) : named(e)} muted={outside} selected={selected === e.id} focusable={day === current} onClick={() => selectEvent(e.id)} />;
                  });
                  const name = dayLabel(day, locale);
                  return (
                    <MonthCell key={day} name={name} outside={outside} focused={day === current} weekend={[0, 6].includes(new Date(utc(day)).getUTCDay())} loading={loading}
                      badge={<DateBadge label={outside && (day === days[0] || day.endsWith("-01")) ? short.format(utc(day)) : String(Number(day.slice(8)))} name={name} today={day === today} outside={outside}
                        focusable={day === current} onClick={() => openDay(day)} onMove={(by) => move(day, by)} onFocus={() => setFocused(day)} />}
                      lanes={lanes} chips={chips} more={more > 0 ? moreLabel(more) : undefined}
                      moreName={`${moreLabel(more)} ${more === 1 ? "event" : "events"} on ${dayMonth.format(utc(day))}`} onMore={() => openDay(day)} onOpen={() => newOn(day)} />
                  );
                })}
              </MonthWeek>
            );
          })}
        </MonthFrame>
      </div>
    </div>
  );
}
