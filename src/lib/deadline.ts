// Deadlines on messages: how a list row says when one is due, and the times the menu offers.

const DAY = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const startOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
const daysBetween = (a: Date, b: Date) => Math.round((startOf(b).getTime() - startOf(a).getTime()) / 86_400_000);

export function dueLabel(at: number, now: Date): { label: string; tone: "warning" | "danger" } {
  const due = new Date(at * 1000);
  if (due < now) return { label: "Overdue", tone: "danger" };
  const days = daysBetween(now, due);
  const label = days === 0 ? "Due today" : days === 1 ? "Due tomorrow" : days < 7 ? `Due ${DAY[due.getDay()]}` : `Due ${due.getDate()} ${MONTH[due.getMonth()]}`;
  return { label, tone: "warning" };
}

/** Today, tomorrow, this Friday and next Monday, each at 18:00; only those still ahead. */
export function deadlineChoices(now: Date) {
  const at = (days: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, 18, 0);
  const friday = (5 - now.getDay() + 7) % 7;
  const monday = ((1 - now.getDay() + 7) % 7) || 7;
  const all: [string, string, number][] = [["today", "Today", 0], ["tomorrow", "Tomorrow", 1], ["friday", "This Friday", friday], ["week", "Next week", monday]];
  return all
    .filter(([key, , days], i) => at(days) > now && (key !== "friday" || days > 1) && all.findIndex((x) => x[2] === days) === i)
    .map(([key, label, days]) => {
      const d = at(days);
      return { key, label, hint: days === 0 ? "18:00" : `${DAY[d.getDay()]} 18:00`, at: Math.floor(d.getTime() / 1000) };
    });
}
