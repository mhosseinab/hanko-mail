// Deadlines in the sample backend: none at first, set from the menu. With `?deadlines=1` in the
// address, three are set already (frame 6a): Lena's checklist due Friday (a week on, on a Friday), Theo's overdue since yesterday, one a week on. Relative to the real clock,
// which the list's "Due Fri" and "Overdue" are read against.
import type { Backend } from "../index";
import { messages } from "./data";
import { changed } from "./state";

type DeadlinesApi = Pick<Backend, "setDeadline" | "listDeadlines">;

const due = new Map<number, number>();
let seeded = typeof location === "undefined" || !new URLSearchParams(location.search).has("deadlines");
/** Seeded on first use, not at load: screen mode freezes the clock after this module loads. */
function seed() {
  if (seeded) return;
  seeded = true;
  const now = new Date();
  const toFriday = (5 - now.getDay() + 7) % 7;
  const day = (days: number, h: number) => Math.floor(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, h, 0).getTime() / 1000);
  const list: [string, string, number][] = [["Lena Meyer", "Launch checklist — final review", day(toFriday || 7, 15)], ["Theo Grant", "Release notes are approved", day(-1, 9)], ["Studio North", "Website feedback", day(7, 18)]];
  for (const [from, subject, when] of list) {
    const m = messages.find((x) => x.fromName === from && x.subject === subject);
    if (m) due.set(m.id, when);
  }
}

/** Whether a message has a deadline, for the Due view. */
export const hasDeadline = (id: number) => (seed(), due.has(id));

export const deadlines: DeadlinesApi = {
  setDeadline: async (ids, at) => {
    seed();
    for (const id of ids) if (at === null) due.delete(id); else due.set(id, at);
    changed(0);
  },
  listDeadlines: async () => (seed(), [...due].map(([id, dueAt]) => ({ id, dueAt })).sort((a, b) => a.dueAt - b.dueAt)),
};
