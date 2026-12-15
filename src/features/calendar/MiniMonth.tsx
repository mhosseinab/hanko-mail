import { useEffect, useRef, useState } from "react";
import { addDays, firstDayOfWeek, monthWeeks, type Day } from "../../lib/calendar/dates";
import { calendarLocale, currentDay } from "../../state";
import { DayButton } from "../../ui/DayButton";
import { IconButton } from "../../ui/IconButton";
import { Text } from "../../ui/Text";

const utc = (day: Day) => Date.parse(`${day}T00:00:00Z`);

/** The first day of the month `by` months after the one holding `day`. */
const monthOf = (day: Day, by = 0) => new Date(Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1 + by, 1)).toISOString().slice(0, 10);

/** The small month in the calendar's sidebar: its own arrows page through months; a click on a day
 * moves the views to it. It follows the views when they move to another month. One day is a Tab
 * stop; the arrows move the focus between the days, into the month before or after at an edge. */
export function MiniMonth({ anchor, onDay }: { anchor: Day; onDay: (day: Day) => void }) {
  const [month, setMonth] = useState(() => monthOf(anchor));
  useEffect(() => setMonth(monthOf(anchor)), [anchor]);
  const locale = calendarLocale();
  const weeks = monthWeeks(month, firstDayOfWeek(locale));
  const now = currentDay();
  const days = weeks.flat();
  const [focused, setFocused] = useState(anchor);
  useEffect(() => setFocused(anchor), [anchor]);
  const current = days.includes(focused) ? focused : days.includes(anchor) ? anchor : month;
  const grid = useRef<HTMLDivElement>(null);
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    grid.current?.querySelector<HTMLElement>("button[tabindex='0']")?.focus();
  }, [current]);
  const move = (by: number) => {
    const to = addDays(current, by);
    moved.current = true;
    setFocused(to);
    if (!days.includes(to)) setMonth(monthOf(to));
  };
  const title = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }).format(utc(month));
  const initial = new Intl.DateTimeFormat(locale, { weekday: "narrow", timeZone: "UTC" });
  const long = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
  return (
    <div role="group" aria-label={title} className="flex shrink-0 flex-col gap-1 py-2">
      <div className="flex h-7 items-center gap-1 pl-1">
        <span className="min-w-0 flex-1 truncate"><Text variant="strong">{title}</Text></span>
        <IconButton icon="chevron-left" label="Previous month" size={24} onClick={() => setMonth(monthOf(month, -1))} />
        <IconButton icon="chevron-right" label="Next month" size={24} onClick={() => setMonth(monthOf(month, 1))} />
      </div>
      <div aria-hidden="true" className="grid grid-cols-7 justify-items-center">
        {weeks[0].map((d) => <span key={d} className="flex h-6 items-center"><Text variant="small" tone="muted">{initial.format(utc(d))}</Text></span>)}
      </div>
      <div ref={grid} className="grid grid-cols-7 justify-items-center gap-y-0.5">
        {days.map((d) => (
          <DayButton key={d} day={Number(d.slice(8))} name={long.format(utc(d))} today={d === now} chosen={d === anchor} outside={d.slice(0, 7) !== month.slice(0, 7)}
            focusable={d === current} onClick={() => onDay(d)} onMove={move} onFocus={() => setFocused(d)} />
        ))}
      </div>
    </div>
  );
}
