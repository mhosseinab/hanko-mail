import type { KeyboardEvent } from "react";
import { FOCUS } from "./Button";

/** The arrow keys and the days they move by in a month grid. */
const MOVES: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };

/** One day of the mini month: 28 round, today filled in the brand colour, the chosen day (the one
 * the views show) tinted and pressed, days of the months either side muted. `name` is the full
 * date, for assistive tech. Only one day is a Tab stop (`focusable`), and the arrows ask to move
 * by `onMove`. */
export function DayButton({ day, name, today, chosen, outside, focusable, onClick, onMove, onFocus }: {
  day: number; name: string; today?: boolean; chosen?: boolean; outside?: boolean; focusable: boolean;
  onClick: () => void; onMove: (days: number) => void; onFocus: () => void;
}) {
  const look = today ? "bg-brand text-on-accent" : chosen ? "bg-selected text-brand-text" : outside ? "text-muted hover:bg-subtle" : "text-primary hover:bg-subtle";
  const key = (e: KeyboardEvent<HTMLButtonElement>) => {
    const by = MOVES[e.key];
    if (by === undefined || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    // The arrows belong to the mini month here, not to the calendar's next and previous period.
    e.preventDefault();
    e.stopPropagation();
    onMove(by);
  };
  return (
    <button type="button" aria-label={name} aria-current={today ? "date" : undefined} aria-pressed={!!chosen} tabIndex={focusable ? 0 : -1}
      onClick={onClick} onKeyDown={key} onFocus={onFocus}
      className={`flex size-7 cursor-pointer items-center justify-center rounded-pill text-small ${look} ${FOCUS}`}>
      {day}
    </button>
  );
}
