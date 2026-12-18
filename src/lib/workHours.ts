export const defaults = { start: "09:00", end: "18:00", lunch: "12:30", pause: 30, buffer: 0 };
export type Hours = typeof defaults;
type Interval = { at: number; end: number };

export function freeTime(now: Date, busy: Interval[], hours: Hours) {
  const at = (time: string) => {
    const [h, m] = time.split(":").map(Number);
    return new Date(now).setHours(h, m, 0, 0) / 1000;
  };
  const end = at(hours.end);
  let cursor = Math.max(at(hours.start), Math.ceil(now.getTime() / 60000) * 60);
  const gaps: Interval[] = [];
  const taken = busy.map(b => ({ at: b.at - hours.buffer * 60, end: b.end + hours.buffer * 60 }));
  if (hours.pause) taken.push({ at: at(hours.lunch), end: at(hours.lunch) + hours.pause * 60 });
  for (const item of taken.sort((a,b) => a.at - b.at)) {
    if (cursor >= end) break;
    if (item.at > cursor) gaps.push({ at: cursor, end: Math.min(item.at, end) });
    cursor = Math.max(cursor, item.end);
  }
  if (cursor < end) gaps.push({ at: cursor, end });
  return { gaps, minutes: gaps.reduce((sum, g) => sum + Math.floor((g.end - g.at) / 60), 0) };
}

export type Repeat = "once" | "daily" | "weekdays";
export function readingTime(first: number | undefined, repeat: Repeat = "once", now: Date) {
  if (!first || repeat === "once" || first > now.getTime()) return first;
  const d = new Date(first);
  d.setFullYear(now.getFullYear(), now.getMonth(), now.getDate());
  while (repeat === "weekdays" && d.getDay() % 6 === 0) d.setDate(d.getDate() + 1);
  return d.getTime();
}
