// "Jump to": where a period starts and ends, and the message the list scrolls to.
import type { ListSort } from "../../types";

export type JumpPeriod = "yesterday" | "week" | "month" | "year";
type Bound = { start: number; end: number };

const secs = (d: Date) => Math.floor(d.getTime() / 1000);

/** The period before the current one (weeks start on Monday), or one typed day ("2026-11-03"). */
export function jumpBound(to: JumpPeriod | string, now: Date): Bound {
  const y = now.getFullYear(), m = now.getMonth(), d = now.getDate();
  const monday = d - ((now.getDay() + 6) % 7);
  const span: Record<JumpPeriod, [Date, Date]> = {
    yesterday: [new Date(y, m, d - 1), new Date(y, m, d)],
    week: [new Date(y, m, monday - 7), new Date(y, m, monday)],
    month: [new Date(y, m - 1, 1), new Date(y, m, 1)],
    year: [new Date(y - 1, 0, 1), new Date(y, 0, 1)],
  };
  if (to in span) {
    const [a, b] = span[to as JumpPeriod];
    return { start: secs(a), end: secs(b) };
  }
  const [ty, tm, td] = to.split("-").map(Number);
  return { start: secs(new Date(ty, tm - 1, td)), end: secs(new Date(ty, tm - 1, td + 1)) };
}

/** Newest on top: the first message before the end; oldest on top: the first from the start. */
export function jumpTarget(items: { id: number; date: number }[], b: Bound, sort: ListSort): number | null {
  const hit = items.find((x) => (sort === "newest" ? x.date < b.end : x.date >= b.start));
  return hit?.id ?? null;
}
