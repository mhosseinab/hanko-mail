import type { ReactNode } from "react";
import { FOCUS } from "./Button";

/** The six calendar colours (src/design/tokens.css): the soft ground and the text on it. */
const HUES = [
  "bg-cal-0-bg text-cal-0-ink",
  "bg-cal-1-bg text-cal-1-ink",
  "bg-cal-2-bg text-cal-2-ink",
  "bg-cal-3-bg text-cal-3-ink",
  "bg-cal-4-bg text-cal-4-ink",
  "bg-cal-5-bg text-cal-5-ink",
];

/** An event in its calendar's colour, one line 18 high in small text ("Event chip · month grid").
 * `label` names it for assistive tech; `selected` rings it. An all-day event that goes on from the
 * week before or into the next has square ends on that side. `focusable` false takes it out of the
 * Tab order (a month grid's day that does not have the focus). */
export function EventButton({ hue, label, selected, muted, before, after, focusable = true, onClick, children }: {
  hue: number; label: string; selected?: boolean; muted?: boolean; before?: boolean; after?: boolean; focusable?: boolean; onClick: () => void; children: ReactNode;
}) {
  const ends = `${before ? "rounded-l-none" : "rounded-l-1"} ${after ? "rounded-r-none" : "rounded-r-1"}`;
  return (
    <button type="button" aria-label={label} aria-pressed={!!selected} tabIndex={focusable ? undefined : -1} onClick={(e) => (e.stopPropagation(), onClick())}
      className={`flex h-4.5 w-full min-w-0 cursor-pointer items-center gap-1 overflow-hidden whitespace-nowrap px-1.5 text-left text-small ${HUES[((hue % 6) + 6) % 6]} ${ends} ${muted ? "opacity-60" : ""} ${selected ? "ring-2 ring-focus focus-visible:ring-0" : ""} ${FOCUS}`}>
      {children}
    </button>
  );
}
