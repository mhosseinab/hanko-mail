// Calendar days and wall clocks in a time zone, for the calendar views. A day is "YYYY-MM-DD", the
// form all-day events carry; days compare as strings. Zones are IANA names read through Intl.

/** A calendar day, "YYYY-MM-DD". */
export type Day = string;

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

const pad = (n: number, width = 2) => String(n).padStart(width, "0");

/** The day's midnight as if it were UTC, in milliseconds: plain arithmetic on dates. */
function dayMs(day: Day): number {
  const [y, m, d] = day.split("-").map(Number);
  return Date.UTC(y, m - 1, d);
}

function fromMs(ms: number): Day {
  const d = new Date(ms);
  return `${pad(d.getUTCFullYear(), 4)}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;
}

/** The day `n` days after `day` (before it when `n` is negative). */
export function addDays(day: Day, n: number): Day {
  return fromMs(dayMs(day) + n * DAY);
}

/** Whole days from `from` to `to`. */
export function daysBetween(from: Day, to: Day): number {
  return Math.round((dayMs(to) - dayMs(from)) / DAY);
}

/** 0 for Sunday to 6 for Saturday. */
function weekday(day: Day): number {
  return new Date(dayMs(day)).getUTCDay();
}

/** The locale's first day of the week, 0 for Sunday to 6 for Saturday; Monday when the runtime does not know. */
export function firstDayOfWeek(locale: string): number {
  try {
    const l = new Intl.Locale(locale) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } };
    const first = (l.getWeekInfo?.() ?? l.weekInfo)?.firstDay;
    if (first) return first % 7;
  } catch {
    // Not a locale Intl can read: fall through to Monday.
  }
  return 1;
}

/** The seven days of the week that holds `day`, starting on `firstDay`. */
export function weekDays(day: Day, firstDay: number): Day[] {
  const start = addDays(day, -((weekday(day) - firstDay + 7) % 7));
  return Array.from({ length: 7 }, (_, i) => addDays(start, i));
}

/** The weeks that cover the month of `day`, each seven days long, starting on `firstDay`. */
export function monthWeeks(day: Day, firstDay: number): Day[][] {
  const first = `${day.slice(0, 7)}-01`;
  const next = fromMs(Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)), 1));
  const weeks: Day[][] = [];
  for (let week = weekDays(first, firstDay); week[0] < next; week = weekDays(addDays(week[0], 7), firstDay)) weeks.push(week);
  return weeks;
}

const clocks = new Map<string, Intl.DateTimeFormat>();

/** The day and minutes since midnight that a clock in `zone` shows at `ms`. */
export function wallClock(ms: number, zone: string): { day: Day; minutes: number } {
  let f = clocks.get(zone);
  if (!f) {
    const fields = { year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric" } as const;
    f = new Intl.DateTimeFormat("en-US", { ...fields, hourCycle: "h23", timeZone: zone });
    clocks.set(zone, f);
  }
  const p = Object.fromEntries(f.formatToParts(ms).map((x) => [x.type, Number(x.value)]));
  return { day: `${pad(p.year, 4)}-${pad(p.month)}-${pad(p.day)}`, minutes: p.hour * 60 + p.minute };
}

/** How far the clock in `zone` is ahead of UTC at `ms`, in milliseconds. */
function offset(ms: number, zone: string): number {
  const w = wallClock(ms, zone);
  return dayMs(w.day) + w.minutes * MINUTE - Math.floor(ms / MINUTE) * MINUTE;
}

/**
 * The instant a clock in `zone` shows `minutes` past midnight on `day`. A time a clock change skips
 * moves forward by the change; a time it repeats is its first occurrence.
 */
export function zonedInstant(day: Day, minutes: number, zone: string): number {
  const wall = dayMs(day) + minutes * MINUTE;
  // The offsets a day either side; no zone changes its clock twice within two days.
  const before = wall - offset(wall - DAY, zone);
  const after = wall - offset(wall + DAY, zone);
  const shows = (ms: number) => {
    const w = wallClock(ms, zone);
    return dayMs(w.day) + w.minutes * MINUTE === wall;
  };
  const matches = [before, after].filter(shows);
  // Skipped: the offset before the change puts the time just after the gap.
  return matches.length ? Math.min(...matches) : before;
}

/** The day it is at `nowMs` in `zone`. */
export function today(nowMs: number, zone: string): Day {
  return wallClock(nowMs, zone).day;
}

/** The Unix-second range [fromUtc, toUtc) that covers the given days in `zone`, for listing their events. */
export function rangeWindow(days: Day[], zone: string): { fromUtc: number; toUtc: number } {
  return {
    fromUtc: zonedInstant(days[0], 0, zone) / 1000,
    toUtc: zonedInstant(addDays(days[days.length - 1], 1), 0, zone) / 1000,
  };
}
