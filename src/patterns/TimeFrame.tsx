import type { ReactNode, Ref } from "react";

/** One hour of the time grid, in px (frames 34 and 35). */
export const HOUR_PX = 52;
const COLUMNS = (n: number) => ({ gridTemplateColumns: `repeat(${n}, minmax(0, 1fr))` });
/** Every row keeps the scrollbar's room, so the heads, the all-day row and the columns line up. */
const ROW = "flex shrink-0 overflow-y-hidden [scrollbar-gutter:stable]";

/** The week or day grid's frame (frames 34 and 35): a bordered box with the heads, the all-day row and the hours. */
export function TimeFrame({ busy, children }: { busy?: boolean; children: ReactNode }) {
  return <div aria-busy={busy || undefined} className="flex h-full min-h-0 flex-col overflow-clip rounded-4 border border-border bg-surface">{children}</div>;
}

/** The day heads over the columns: "MON 7", today's number filled in the brand colour, and in day
 * view the day's summary ("5 events · 3 hours 30 minutes busy") after it. */
export function DayHeads({ heads, summary }: { heads: { weekday: string; day: string; name: string; today?: boolean }[]; summary?: string }) {
  return (
    <div className={`${ROW} border-b border-border bg-subtle`}>
      <span className="w-14 shrink-0" />
      <div className="grid min-w-0 flex-1" style={COLUMNS(heads.length)}>
        {heads.map((h) => (
          <span key={h.name} role="heading" aria-level={3} aria-label={h.name} aria-current={h.today ? "date" : undefined} className="flex h-11 min-w-0 items-center gap-2 px-2.5">
            <span className="text-caption uppercase text-secondary">{h.weekday}</span>
            <span className={`inline-flex h-7 min-w-7 shrink-0 items-center justify-center rounded-pill px-1.5 text-heading ${h.today ? "bg-brand text-on-accent" : "text-primary"}`}>{h.day}</span>
            {summary && <span className="min-w-0 truncate text-small text-secondary">{summary}</span>}
          </span>
        ))}
      </div>
    </div>
  );
}

/** The all-day row: "All day" in the gutter, and the bars in lanes over `columns` days. */
export function AllDayFrame({ columns, weekends, children }: { columns: number; weekends: boolean[]; children: ReactNode }) {
  return (
    <div className={`${ROW} border-b border-border`}>
      <span className="w-14 shrink-0 px-2 pt-1.5 text-small text-muted">All day</span>
      <div className="relative grid min-h-8 min-w-0 flex-1 auto-rows-[18px] gap-y-0.5 py-1.5" style={COLUMNS(columns)}>
        {weekends.map((w, i) => (
          <span key={i} aria-hidden="true" className={`absolute inset-y-0 border-l border-border ${w ? "bg-subtle" : ""}`} style={{ left: `${(i * 100) / columns}%`, width: `${100 / columns}%` }} />
        ))}
        {children}
      </div>
    </div>
  );
}

/** A bar's place in the all-day row: from `start` (0-based) over `span` days, in `lane`. */
export function AllDaySlot({ start, span, lane, children }: { start: number; span: number; lane: number; children: ReactNode }) {
  return <span className="relative flex min-w-0 px-0.5" style={{ gridColumn: `${start + 1} / span ${span}`, gridRow: lane + 1 }}>{children}</span>;
}

/** The scrolling hours: the hour labels in the gutter, then `columns` day columns, 24 hours tall,
 * with the "now" line (`marker`) over them. */
export function TimeBody({ ref, hours, columns, marker, children }: { ref: Ref<HTMLDivElement>; hours: string[]; columns: number; marker?: ReactNode; children: ReactNode }) {
  return (
    <div ref={ref} data-testid="time-grid-scroll" className="min-h-0 flex-1 overflow-y-auto [scrollbar-gutter:stable]">
      <div className="relative flex" style={{ height: 24 * HOUR_PX }}>
        <div aria-hidden="true" className="relative w-14 shrink-0">
          {hours.map((h, i) => i > 0 && (
            <span key={h} className="absolute left-2 -translate-y-1/2 bg-surface text-small tabular-nums text-muted" style={{ top: i * HOUR_PX }}>{h}</span>
          ))}
        </div>
        <div className="grid min-w-0 flex-1" style={COLUMNS(columns)}>{children}</div>
        {marker}
      </div>
    </div>
  );
}

/** One day's column of the hours, with a line each hour; weekends are tinted. Its blocks go inside. */
export function DayColumn({ name, weekend, children }: { name: string; weekend?: boolean; children: ReactNode }) {
  return (
    <div role="group" aria-label={name} className={`relative min-w-0 border-l border-border ${weekend ? "bg-subtle" : ""}`}>
      {Array.from({ length: 23 }, (_, i) => (
        <span key={i} aria-hidden="true" className="absolute inset-x-0 border-t border-border" style={{ top: (i + 1) * HOUR_PX }} />
      ))}
      {children}
    </div>
  );
}

/** The red "now" line, its dot, and the time in the gutter. `top` is a share of the day; `left`
 * and `width` place the line over the columns (shares of their width). */
export function NowMarker({ time, top, left, width }: { time: string; top: number; left: number; width: number }) {
  return (
    <div role="img" aria-label={`Now, ${time}`} className="pointer-events-none absolute inset-x-0 z-[3] flex" style={{ top: `${top * 100}%` }}>
      <span aria-hidden="true" className="absolute left-1 -translate-y-1/2 bg-surface px-1 text-small tabular-nums text-danger">{time}</span>
      <span className="relative ml-14 min-w-0 flex-1">
        <span data-testid="now-line" className="absolute h-0 border-t-2 border-danger" style={{ left: `${left * 100}%`, width: `${width * 100}%`, top: -1 }}>
          <span className="absolute -left-1 -top-1.5 size-2.5 rounded-pill bg-danger" />
        </span>
      </span>
    </div>
  );
}
