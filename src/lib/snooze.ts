// The snooze menu's choices: when each one wakes the message, and how the menu shows it.

interface SnoozeChoice {
  key: "later" | "tomorrow" | "weekend" | "week";
  label: string;
  /** Unix seconds. */
  at: number;
  /** "18:00" today, otherwise "Fri 08:00". */
  hint: string;
}

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const two = (n: number) => String(n).padStart(2, "0");

function at(base: Date, addDays: number, hour: number): Date {
  const d = new Date(base);
  d.setDate(d.getDate() + addDays);
  d.setHours(hour, 0, 0, 0);
  return d;
}

export function snoozeChoices(now: Date): SnoozeChoice[] {
  // Later today is 18:00, or three hours on once that is less than an hour away.
  const evening = at(now, 0, 18);
  const later = evening.getTime() - now.getTime() >= 3600_000 ? evening : new Date(Math.ceil((now.getTime() + 3 * 3600_000) / 3600_000) * 3600_000);
  const day = now.getDay();
  // This weekend: the coming Saturday at 09:00; on a Saturday or Sunday, the next one.
  const toSaturday = day === 6 ? 7 : 6 - day;
  // Next week: the coming Monday at 08:00.
  const toMonday = ((8 - day) % 7) || 7;
  const hint = (d: Date) => (d.toDateString() === now.toDateString() ? "" : `${DAYS[d.getDay()]} `) + `${two(d.getHours())}:${two(d.getMinutes())}`;
  const choices: [SnoozeChoice["key"], string, Date][] = [
    ["later", "Later today", later],
    ["tomorrow", "Tomorrow", at(now, 1, 8)],
    ["weekend", "This weekend", at(now, toSaturday, 9)],
    ["week", "Next week", at(now, toMonday, 8)],
  ];
  return choices.map(([key, label, d]) => ({ key, label, at: Math.floor(d.getTime() / 1000), hint: hint(d) }));
}

/** The composer's Send later times: later today, tomorrow at 08:00 and the coming Monday at 08:00. */
export function sendLaterChoices(now: Date): { key: string; label: string; at: number; hint: string }[] {
  const [later, tomorrow, , week] = snoozeChoices(now);
  return [{ ...later }, { ...tomorrow, label: "Tomorrow morning" }, { ...week, label: "Monday morning" }];
}

/** "Set aside": snoozed with no date. The engine never reaches this time (9999-12-31), so the
 * message waits in Snoozed until it is brought back, and hiding, undo and counts work as for snooze. */
export const SET_ASIDE = 253_402_300_799;
export const isSetAside = (until: number | null | undefined) => until === SET_ASIDE;
