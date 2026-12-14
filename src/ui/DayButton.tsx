import { FOCUS } from "./Button";

/** One day of the mini month: 28 round, today filled in the brand colour, the chosen day (the one
 * the views show) tinted and pressed, days of the months either side muted. `name` is the full
 * date, for assistive tech. */
export function DayButton({ day, name, today, chosen, outside, onClick }: { day: number; name: string; today?: boolean; chosen?: boolean; outside?: boolean; onClick: () => void }) {
  const look = today ? "bg-brand text-on-accent" : chosen ? "bg-selected text-brand-text" : outside ? "text-muted hover:bg-subtle" : "text-primary hover:bg-subtle";
  return (
    <button type="button" aria-label={name} aria-current={today ? "date" : undefined} aria-pressed={!!chosen} onClick={onClick}
      className={`flex size-7 cursor-pointer items-center justify-center rounded-pill text-small ${look} ${FOCUS}`}>
      {day}
    </button>
  );
}
