// Where events go in the calendar views: blocks in a day column, side-by-side columns for overlapping
// blocks, all-day bars in week rows, month-cell overflow and the "now" line. Pure functions on plain
// values; the views turn the shares of a day into pixels.
import { addDays, daysBetween, wallClock, zonedInstant, type Day } from "./dates";

/** The times of an event, as `CalendarEvent` carries them: Unix seconds when timed, days when all-day (end exclusive). */
interface EventTimes {
  startUtc: number | null;
  endUtc: number | null;
  startDate: string | null;
  endDate: string | null;
}

/** The part of a timed event inside one day, in minutes after that day's midnight on the wall clock. */
interface Segment<T> {
  event: T;
  startMin: number;
  endMin: number;
}

const DAY_MINUTES = 24 * 60;
/** The least room a block takes, so an event without length can still be seen and clicked. */
const MIN_BLOCK = 15;
const COMPACT_UNDER = 30;

const visualEnd = (s: { startMin: number; endMin: number }) => Math.max(s.endMin, s.startMin + MIN_BLOCK);

/** The timed events that fall on `day` in `zone`, clipped to it, by start and the longer first. */
export function daySegments<T extends EventTimes>(events: T[], day: Day, zone: string): Segment<T>[] {
  const dayStart = zonedInstant(day, 0, zone);
  const dayEnd = zonedInstant(addDays(day, 1), 0, zone);
  const out: Segment<T>[] = [];
  for (const event of events) {
    if (event.startUtc === null || event.endUtc === null) continue;
    const start = event.startUtc * 1000;
    const end = Math.max(event.endUtc * 1000, start);
    const inside = start === end ? start >= dayStart && start < dayEnd : start < dayEnd && end > dayStart;
    if (!inside) continue;
    const startMin = start <= dayStart ? 0 : wallClock(start, zone).minutes;
    // In an hour a clock change repeats, the wall clock can run back to or before the start: then keep
    // the block as long as the time that passes. Otherwise the wall clock places the end.
    const elapsed = Math.round((Math.min(end, dayEnd) - Math.max(start, dayStart)) / 60_000);
    const wallEnd = wallClock(end, zone).minutes;
    const endMin = end >= dayEnd ? DAY_MINUTES : Math.min(DAY_MINUTES, wallEnd <= startMin ? startMin + elapsed : wallEnd);
    out.push({ event, startMin, endMin });
  }
  return out.sort((a, b) => a.startMin - b.startMin || b.endMin - a.endMin);
}

/** A block's top and height as shares of the day; `compact` when it is under 30 minutes, so the time goes in the title line. */
export function blockGeometry(startMin: number, endMin: number): { top: number; height: number; compact: boolean } {
  return { top: startMin / DAY_MINUTES, height: (visualEnd({ startMin, endMin }) - startMin) / DAY_MINUTES, compact: endMin - startMin < COMPACT_UNDER };
}

/**
 * Columns for blocks that overlap. Blocks that overlap, directly or through others, form a cluster
 * and share its width equally: a block's left edge is `column / columns` of the day's width.
 */
export function overlapColumns<T>(segments: Segment<T>[]): (Segment<T> & { column: number; columns: number })[] {
  const sorted = [...segments].sort((a, b) => a.startMin - b.startMin || b.endMin - a.endMin);
  const out: (Segment<T> & { column: number; columns: number })[] = [];
  let cluster: typeof out = [];
  let ends: number[] = [];
  let clusterEnd = -Infinity;
  const close = () => {
    for (const placed of cluster) placed.columns = ends.length;
    cluster = [];
    ends = [];
  };
  for (const s of sorted) {
    if (s.startMin >= clusterEnd) close();
    let column = ends.findIndex((end) => end <= s.startMin);
    if (column < 0) column = ends.length;
    ends[column] = visualEnd(s);
    clusterEnd = cluster.length ? Math.max(clusterEnd, visualEnd(s)) : visualEnd(s);
    const placed = { ...s, column, columns: 0 };
    cluster.push(placed);
    out.push(placed);
  }
  close();
  return out;
}

/** The last day an all-day event covers (its end date is exclusive; a missing or early end means one day). */
function lastDay(e: EventTimes): Day {
  const start = e.startDate as Day;
  return e.endDate && e.endDate > start ? addDays(e.endDate, -1) : start;
}

/**
 * The all-day events of one week row, one segment each, in lanes that do not collide. Events on
 * days the row does not show are dropped, which also drops the extra rows `listEvents` returns
 * for the day on each side of its range.
 */
export function weekRowSegments<T extends EventTimes>(events: T[], week: Day[]) {
  const first = week[0];
  const last = week[week.length - 1];
  const rows = events
    .filter((e) => e.startDate !== null && e.startDate <= last && lastDay(e) >= first)
    .map((event) => {
      const startCol = Math.max(0, daysBetween(first, event.startDate as Day));
      const endCol = Math.min(week.length - 1, daysBetween(first, lastDay(event)));
      return { event, startCol, span: endCol - startCol + 1, lane: 0, continuesBefore: (event.startDate as Day) < first, continuesAfter: lastDay(event) > last };
    })
    .sort((a, b) => a.startCol - b.startCol || b.span - a.span);
  const laneEnds: number[] = [];
  for (const row of rows) {
    let lane = laneEnds.findIndex((end) => end < row.startCol);
    if (lane < 0) lane = laneEnds.length;
    laneEnds[lane] = row.startCol + row.span - 1;
    row.lane = lane;
  }
  return rows;
}

/** A day's events for a month cell or the agenda: all-day ones first, then timed ones by start. */
export function dayEvents<T extends EventTimes>(events: T[], day: Day, zone: string): T[] {
  const allDay = events
    .filter((e) => e.startDate !== null && e.startDate <= day && lastDay(e) >= day)
    .sort((a, b) => (a.startDate as Day).localeCompare(b.startDate as Day) || lastDay(b).localeCompare(lastDay(a)));
  return [...allDay, ...daySegments(events, day, zone).map((s) => s.event)];
}

/** How many of `count` events a cell with room for `lines` lines shows, and how many go into "+N more" on the last line. */
export function overflow(count: number, lines: number): { shown: number; more: number } {
  if (count <= lines) return { shown: count, more: 0 };
  const shown = Math.max(0, lines - 1);
  return { shown, more: count - shown };
}

/** Where the "now" line sits on `day`, as a share of the day; null when it is not that day. */
export function nowPosition(nowMs: number, day: Day, zone: string): number | null {
  const clock = wallClock(nowMs, zone);
  return clock.day === day ? clock.minutes / DAY_MINUTES : null;
}

/** The minutes of a day that its timed segments cover together, overlaps counted once. */
export function coveredMinutes(segments: { startMin: number; endMin: number }[]): number {
  let total = 0;
  let until = -Infinity;
  for (const s of [...segments].sort((a, b) => a.startMin - b.startMin)) {
    const from = Math.max(s.startMin, until);
    if (s.endMin > from) total += s.endMin - from;
    until = Math.max(until, s.endMin);
  }
  return total;
}
