import type { KeyboardEvent, ReactNode } from "react";
import { FOCUS } from "./Button";

/** The six calendar colours (src/design/tokens.css): the soft ground, the text on it and the solid left edge. */
const HUES = [
  "bg-cal-0-bg text-cal-0-ink border-cal-0",
  "bg-cal-1-bg text-cal-1-ink border-cal-1",
  "bg-cal-2-bg text-cal-2-ink border-cal-2",
  "bg-cal-3-bg text-cal-3-ink border-cal-3",
  "bg-cal-4-bg text-cal-4-ink border-cal-4",
  "bg-cal-5-bg text-cal-5-ink border-cal-5",
];

/** A calendar colour's ground, ink and left edge, for any hue number. */
export const hueClasses = (hue: number) => HUES[((hue % 6) + 6) % 6];

/** The arrow keys and the step they ask for: the next block in time order, or the one before. */
const MOVES: Record<string, 1 | -1> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

/**
 * A timed event in a day column ("Event block"): its calendar's soft colour with a solid left edge,
 * filling the box it is placed in, in small text. `label` names it for assistive tech; `selected`
 * draws the selected ring. In a time grid only one block is a Tab stop (`focusable`), and the
 * arrows ask to move by `onMove`.
 */
export function BlockButton({ hue, label, selected, focusable, onClick, onMove, onFocus, children }: {
  hue: number; label: string; selected?: boolean; focusable: boolean;
  onClick: () => void; onMove: (by: 1 | -1) => void; onFocus: () => void; children: ReactNode;
}) {
  const key = (e: KeyboardEvent<HTMLButtonElement>) => {
    const by = MOVES[e.key];
    if (by === undefined || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    // The arrows belong to the grid here, not to the calendar's next and previous period.
    e.preventDefault();
    e.stopPropagation();
    onMove(by);
  };
  return (
    <button type="button" aria-label={label} aria-pressed={!!selected} tabIndex={focusable ? 0 : -1}
      onClick={(e) => (e.stopPropagation(), onClick())} onKeyDown={key} onFocus={onFocus}
      className={`flex size-full min-w-0 cursor-pointer flex-col items-stretch overflow-hidden rounded-1 border-l-3 px-1.5 text-left text-small ${hueClasses(hue)} ${selected ? "ring-2 ring-focus focus-visible:ring-0" : ""} ${FOCUS}`}>
      {children}
    </button>
  );
}
