import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { addDays, today as dayOf, wallClock, type Day } from "../../lib/calendar/dates";
import { dayLabel, timeRange } from "../../lib/calendar/format";
import { blockGeometry, daySegments, overlapColumns } from "../../lib/calendar/layout";
import { calendarLocale, useApp } from "../../state";
import { EventBlock } from "../../patterns/EventBlock";
import { DayColumn, DayHeads, HOUR_PX, TimeBody, TimeFrame } from "../../patterns/TimeFrame";
import { Banner } from "../../ui/Banner";
import type { CalendarEvent } from "../../types";
import { AllDayRow } from "./AllDayRow";
import { NowLine, useMinute } from "./NowLine";

/** The computer's time zone, which the views are drawn in. */
const systemZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
const utc = (day: Day) => Date.parse(`${day}T00:00:00Z`);
/** The hour the grid shows at the top at first, with room above for its label, in px. */
const FIRST_HOUR = 7;
const LABEL_ROOM = 8;
/** A block shorter than this, in px, has room for one line only (two lines of small text, and padding). */
const TWO_LINES = 38;
/** A click or drag on empty time snaps to this many minutes; a drag is a move of more px than this. */
const SNAP = 30;
const DRAG_PX = 4;

/**
 * The hours of `days` (frames 34 and 35): the day heads, the all-day row, and the time grid with
 * the events as blocks, side by side where they overlap, and the "now" line on today. The grid
 * scrolls inside the view and starts at 07:00. A click on a block selects it; the arrows move
 * between the blocks in time order and Enter selects one. A click on empty time opens a new event
 * at that half hour; a drag sets its end too. `summary` follows the day head (day view).
 */
export function TimeGrid({ days, summary }: { days: Day[]; summary?: string }) {
  const events = useApp((s) => s.calendarEvents);
  const calendars = useApp((s) => s.calendars);
  const status = useApp((s) => s.calendarStatus);
  const selected = useApp((s) => s.selectedEvent);
  const timeFormat = useApp((s) => s.settings.time_format);
  const { selectEvent, retryCalendar, openNewEvent } = useApp.getState();
  const locale = calendarLocale();
  const zone = systemZone();
  // Today and the now line follow the same minute clock, so they move together at midnight.
  const now = useMinute();
  const today = dayOf(now, zone);
  const hour12 = timeFormat === "12" ? true : timeFormat === "24" ? false : undefined;
  const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: zone, hour12 });
  const hourLabel = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", timeZone: "UTC", hour12 });
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: zone });
  const weekdayUtc = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" });
  const calendar = (e: CalendarEvent) => calendars.find((c) => c.id === e.calendarId);
  const hue = (e: CalendarEvent) => calendar(e)?.color ?? 0;

  // An event that ends on another day than it starts names the days: "Sat 22:00 – Sun 02:00".
  const when = (e: CalendarEvent) => {
    const start = (e.startUtc as number) * 1000;
    const end = Math.max(start, (e.endUtc as number) * 1000);
    if (wallClock(start, zone).day === wallClock(Math.max(start, end - 1), zone).day) return { time: timeRange(start, end, locale, zone, hour12), start: clock.format(start) };
    const at = (ms: number) => `${weekday.format(ms)} ${clock.format(ms)}`;
    return { time: `${at(start)} – ${at(end)}`, start: at(start) };
  };

  const columns = days.map((day) => ({ day, blocks: overlapColumns(daySegments(events, day, zone)) }));
  // Every block in time order, for the arrow keys: an event over two days is a block on each.
  const order = columns.flatMap(({ day, blocks }) => blocks.map((b) => `${day}:${b.event.id}`));
  const [focused, setFocused] = useState<string | null>(null);
  const tabStop = focused && order.includes(focused) ? focused : (order.find((k) => k.endsWith(`:${selected}`)) ?? order[0]);
  const body = useRef<HTMLDivElement>(null);
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    body.current?.querySelector<HTMLElement>("button[tabindex='0']")?.focus();
  }, [tabStop]);
  const move = (from: string, by: 1 | -1) => {
    const to = order[order.indexOf(from) + by];
    if (!to) return;
    moved.current = true;
    setFocused(to);
  };
  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = FIRST_HOUR * HOUR_PX - LABEL_ROOM;
  }, []);

  // Empty time: the half hour pressed starts a new event; let go elsewhere in the day, it ends there.
  const onPress = (down: PointerEvent) => {
    const target = down.target as HTMLElement;
    const column = target.closest<HTMLElement>("[role=group]");
    const day = days.find((d) => heads[days.indexOf(d)].name === column?.getAttribute("aria-label"));
    if (down.button !== 0 || target.closest("button") || !column || !day) return;
    down.preventDefault();
    const minutesAt = (y: number) => Math.min(1440, Math.max(0, ((y - column.getBoundingClientRect().top) / HOUR_PX) * 60));
    const pressed = minutesAt(down.clientY);
    document.addEventListener("pointerup", (up) => {
      // Up or down: the event spans the half hours between the press and where it was let go.
      const released = minutesAt(up.clientY);
      const from = Math.floor(Math.min(pressed, released) / SNAP) * SNAP;
      if (Math.abs(up.clientY - down.clientY) <= DRAG_PX) return openNewEvent({ start: { day, minutes: from } });
      const to = Math.max(from + SNAP, Math.ceil(Math.max(pressed, released) / SNAP) * SNAP);
      openNewEvent({ start: { day, minutes: from }, end: to >= 1440 ? { day: addDays(day, 1), minutes: 0 } : { day, minutes: to } });
    }, { once: true });
  };

  const heads = days.map((day) => ({ weekday: weekdayUtc.format(utc(day)), day: String(Number(day.slice(8))), name: dayLabel(day, locale), today: day === today }));
  const hours = Array.from({ length: 24 }, (_, h) => hourLabel.format(Date.UTC(2026, 0, 1, h)));
  return (
    <div className="flex h-full min-h-0 flex-col gap-4">
      {status === "error" && <Banner tone="danger" title="Events could not be loaded" text="The calendar shows what it last had." action={{ label: "Retry", onClick: retryCalendar }} />}
      <div className="flex min-h-0 flex-1 flex-col">
        <TimeFrame busy={status === "loading"}>
          <DayHeads heads={heads} summary={summary} />
          <AllDayRow days={days} events={events} locale={locale} hue={hue} calendarName={(e) => calendar(e)?.name ?? "Calendar"} selected={selected} onSelect={selectEvent} />
          <div className="flex min-h-0 flex-1 flex-col" onPointerDown={onPress}>
          <TimeBody ref={body} hours={hours} columns={days.length} marker={<NowLine now={now} days={days} zone={zone} clock={clock} />}>
            {columns.map(({ day, blocks }) => (
              <DayColumn key={day} name={heads[days.indexOf(day)].name} weekend={[0, 6].includes(new Date(utc(day)).getUTCDay())}>
                {blocks.map((b) => {
                  const e = b.event;
                  const key = `${day}:${e.id}`;
                  const g = blockGeometry(b.startMin, b.endMin);
                  // Side by side, a block has room for its start only, without where (frame 34).
                  const { time, start } = when(e);
                  return (
                    <EventBlock key={key} hue={hue(e)} title={e.title} time={b.columns > 1 ? start : time} start={start} place={b.columns > 1 ? undefined : e.location || (e.videoUrl ? "Video call" : undefined)}
                      label={`${e.title}, ${time}, ${calendar(e)?.name ?? "Calendar"}`} top={g.top} height={g.height} column={b.column} columns={b.columns}
                      oneLine={g.compact || g.height * 24 * HOUR_PX < TWO_LINES} selected={selected === e.id} focusable={key === tabStop}
                      onClick={() => selectEvent(e.id)} onMove={(by) => move(key, by)} onFocus={() => setFocused(key)} />
                  );
                })}
              </DayColumn>
            ))}
          </TimeBody>
          </div>
        </TimeFrame>
      </div>
    </div>
  );
}
