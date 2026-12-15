import type { KeyboardEvent } from "react";
import { FOCUS } from "./Button";

/** The arrow keys and the days they move by in a month grid. */
const MOVES: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };

/** A month cell's date number ("Date number"): 28 high, today filled in the brand colour, days of
 * the months either side muted. A button that opens the day; `name` is the full date for assistive
 * tech. In a grid only one day is a Tab stop (`focusable`), and the arrows ask to move by `onMove`. */
export function DateBadge({ label, name, today, outside, focusable, onClick, onMove, onFocus }: {
  label: string; name: string; today?: boolean; outside?: boolean; focusable: boolean;
  onClick: () => void; onMove: (days: number) => void; onFocus: () => void;
}) {
  const look = today ? "min-w-7 justify-center bg-brand text-on-accent" : outside ? "text-muted hover:bg-subtle" : "text-primary hover:bg-subtle";
  const key = (e: KeyboardEvent<HTMLButtonElement>) => {
    const by = MOVES[e.key];
    if (by === undefined || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    // The arrows belong to the grid here, not to the calendar's next and previous period.
    e.preventDefault();
    e.stopPropagation();
    onMove(by);
  };
  return (
    <button type="button" aria-label={name} aria-current={today ? "date" : undefined} tabIndex={focusable ? 0 : -1}
      onClick={(e) => (e.stopPropagation(), onClick())} onKeyDown={key} onFocus={onFocus}
      className={`inline-flex h-7 shrink-0 cursor-pointer items-center whitespace-nowrap rounded-pill px-2 text-ui ${look} ${FOCUS}`}>
      {label}
    </button>
  );
}
