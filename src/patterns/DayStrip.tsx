import { useState, type PointerEvent, type ReactNode } from "react";
import { hueClasses } from "../ui/BlockButton";
import { Icon } from "../ui/Icon";
import { Text } from "../ui/Text";

const HOUR = 48;
const SNAP = 15;

/** One block on the strip, in minutes after midnight; `current` is the event being written. */
interface StripBlock {
  key: string;
  title: string;
  time: string;
  startMin: number;
  endMin: number;
  hue: number;
  current?: boolean;
  column: number;
  columns: number;
}

/**
 * The event dialog's day panel (frame 37): the day's name with its arrows (`nav`), the hours from
 * `fromHour` to `toHour` with a line each, the day's blocks side by side where they overlap, the
 * event being written in the brand colour, the now line (`nowMin`) and a note under it. Dragging the
 * event being written moves it in steps of 15 minutes; `onMove` gets the minutes moved on release.
 */
export function DayStrip({ title, nav, hours, blocks, nowMin, note, onMove }: {
  title: string;
  nav: ReactNode;
  hours: { from: number; to: number; label: (hour: number) => string };
  blocks: StripBlock[];
  nowMin: number | null;
  note?: string;
  onMove?: (minutes: number) => void;
}) {
  const [drag, setDrag] = useState<{ y0: number; by: number } | null>(null);
  const shift = (e: PointerEvent) => drag && Math.round((((e.clientY - drag.y0) / HOUR) * 60) / SNAP) * SNAP;
  const grab = (e: PointerEvent) => {
    if (!onMove || e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDrag({ y0: e.clientY, by: 0 });
  };
  const slide = (e: PointerEvent) => { const by = shift(e); if (drag && by !== null && by !== drag.by) setDrag({ ...drag, by }); };
  const drop = (e: PointerEvent) => { const by = shift(e); setDrag(null); if (by) onMove?.(by); };
  const span = hours.to - hours.from;
  const y = (min: number) => ((min - hours.from * 60) / 60) * HOUR;
  return (
    <section aria-label={title} className="flex h-full w-[340px] shrink-0 flex-col gap-3 border-l border-border bg-subtle p-4">
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1"><Text variant="strong" as="h3" truncate>{title}</Text></span>
        {nav}
      </div>
      <div className="relative shrink-0 overflow-hidden" style={{ height: span * HOUR + 8 }}>
        {Array.from({ length: span + 1 }, (_, i) => (
          <div key={i} aria-hidden="true" className="absolute inset-x-0 flex items-start gap-3" style={{ top: i * HOUR }}>
            <span className="w-11 shrink-0 -translate-y-1/2 text-small text-secondary tabular-nums">{hours.label(hours.from + i)}</span>
            <span className="h-px flex-1 bg-border" />
          </div>
        ))}
        <div className="absolute inset-y-0 right-0 left-14">
          {blocks.map((b) => {
            const by = b.current && drag ? drag.by : 0;
            const top = Math.max(0, y(b.startMin + by));
            const height = Math.max(18, y(b.endMin + by) - top - 2);
            const share = 100 / b.columns;
            const look = b.current ? "bg-brand text-on-accent border-brand" : `${hueClasses(b.hue)} bg-surface`;
            return (
              <div key={b.key} className={`absolute flex min-w-0 flex-col overflow-hidden rounded-2 border-l-3 px-2 py-0.5 text-small ${look} ${b.current && onMove ? "cursor-grab touch-none select-none" : ""}`}
                onPointerDown={b.current ? grab : undefined} onPointerMove={b.current ? slide : undefined}
                onPointerUp={b.current ? drop : undefined} onPointerCancel={b.current ? () => setDrag(null) : undefined}
                style={{ top: top + 1, height, left: `calc(${b.column * share}% + 2px)`, width: `calc(${share}% - 4px)` }}>
                <span className="truncate font-medium">{height < 34 ? `${b.title} · ${b.time.split(" – ")[0]}` : b.title}</span>
                {height >= 34 && <span className="truncate tabular-nums">{b.time}</span>}
              </div>
            );
          })}
          {nowMin !== null && nowMin >= hours.from * 60 && nowMin <= hours.to * 60 && (
            <div aria-hidden="true" className="absolute inset-x-0 h-0.5 bg-danger" style={{ top: y(nowMin) }} />
          )}
        </div>
      </div>
      {note && (
        <div role="status" className="flex items-start gap-2 rounded-3 border border-border bg-surface px-3 py-2">
          <Icon name="info-circle" size={16} tone="secondary" />
          <Text variant="small" tone="secondary">{note}</Text>
        </div>
      )}
    </section>
  );
}
