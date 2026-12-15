import type { ReactNode } from "react";
import { TextButton } from "../ui/TextButton";

/** The month grid's frame (frame 32): a bordered box with the weekdays over the weeks. `busy` while
 * the events load. */
export function MonthFrame({ label, weekdays, busy, children }: { label: string; weekdays: string[]; busy?: boolean; children: ReactNode }) {
  return (
    <div role="grid" aria-label={label} aria-busy={busy || undefined} className="flex flex-1 flex-col overflow-clip rounded-4 border border-border bg-surface">
      <div role="row" className="grid shrink-0 grid-cols-7 border-b border-border bg-subtle">
        {weekdays.map((d) => (
          <span key={d} role="columnheader" className="flex h-8 min-w-0 items-center px-3 text-caption uppercase text-secondary">{d}</span>
        ))}
      </div>
      {children}
    </div>
  );
}

/** One week of the grid. */
export function MonthWeek({ children }: { children: ReactNode }) {
  return <div role="row" className="grid min-h-24 flex-1 basis-0 grid-cols-7 border-b border-border last:border-b-0">{children}</div>;
}

/**
 * One day of the month grid: its date number, the all-day lanes (`lanes`, aligned across the week),
 * the timed events, and "+N more". A click on the cell opens the day. Days of the months either
 * side and weekends are tinted; `loading` draws grey lines in place of events. "+N more" is a Tab
 * stop only on the day that has the grid's focus (`focused`).
 */
export function MonthCell({ name, outside, weekend, focused, badge, lanes, chips, more, moreName, onMore, loading, onOpen }: {
  name: string; outside?: boolean; weekend?: boolean; focused?: boolean; badge: ReactNode;
  /** Each all-day lane: the bar that starts in this cell, or null for room kept (a bar passing, or none). */
  lanes: (ReactNode | null)[]; chips: ReactNode[];
  /** "+2 more", when some events do not fit. */
  more?: string;
  /** What "+N more" reads as to a screen reader ("+2 more events on Friday 11 December"). */
  moreName?: string; onMore: () => void; loading?: boolean; onOpen: () => void;
}) {
  const ground = outside ? "bg-subtle" : weekend ? "bg-canvas" : "bg-surface";
  return (
    <div role="gridcell" aria-label={name} data-outside={outside || undefined} onClick={onOpen}
      className={`flex min-h-0 min-w-0 cursor-pointer flex-col gap-0.5 overflow-x-visible overflow-y-clip border-r border-border px-1.5 pb-1 pt-1.5 last:border-r-0 ${ground}`}>
      <span className="flex h-7 shrink-0 items-center">{badge}</span>
      {loading ? (
        <>
          <span className="h-4.5 w-full shrink-0 rounded-1 bg-subtle" />
          <span className="h-4.5 w-2/3 shrink-0 rounded-1 bg-subtle" />
        </>
      ) : (
        <>
          {lanes.map((slot, i) => <span key={`lane-${i}`} className="flex h-4.5 shrink-0">{slot}</span>)}
          {chips.map((chip, i) => <span key={`chip-${i}`} className="flex h-4.5 shrink-0">{chip}</span>)}
          {more && (
            <span className="flex h-4.5 shrink-0 items-center px-1.5" onClick={(e) => e.stopPropagation()}>
              <TextButton label={more} title={moreName} focusable={!!focused} onClick={onMore} />
            </span>
          )}
        </>
      )}
    </div>
  );
}
