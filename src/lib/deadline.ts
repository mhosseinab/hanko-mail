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
      // As the menu shows it: the time today, the weekday tomorrow, otherwise the date.
      const shown = days === 0 ? "18:00" : days === 1 ? DAY[d.getDay()] : key === "friday" ? `${d.getDate()} ${MONTH[d.getMonth()]}` : `${DAY[d.getDay()]} ${d.getDate()} ${MONTH[d.getMonth()]}`;
      return { key, label, hint: days === 0 ? "18:00" : `${DAY[d.getDay()]} 18:00`, shown, at: Math.floor(d.getTime() / 1000) };
    });
}

const LONG_DAY = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const two = (n: number) => String(n).padStart(2, "0");

/** The bar above a message: "Due today at 18:00", "Due Friday at 15:00", "Due Mon 21 Dec at 18:00". */
export function dueLine(at: number, now: Date): string {
  const due = new Date(at * 1000);
  const days = daysBetween(now, due);
  const day = days === 0 ? "today" : days < 7 ? LONG_DAY[due.getDay()] : `${DAY[due.getDay()]} ${due.getDate()} ${MONTH[due.getMonth()]}`;
  return `Due ${day} at ${two(due.getHours())}:${two(due.getMinutes())}`;
}
