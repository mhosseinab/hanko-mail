import { useEffect, useRef } from "react";
import { Icon, type IconName } from "../ui/Icon";
import { PinChip } from "../ui/PinChip";
import { Text } from "../ui/Text";

export interface DayPin { key: string; x: number; lane: 0 | 1; flip: boolean; label: string; icon: IconName; tone: "warning" | "brand" | "neutral"; past: boolean; onClick: () => void }

const stems = { warning: "bg-warning", brand: "bg-brand", neutral: "bg-secondary" } as const;

// "Your day in mail": 08:00 to 20:00, the part gone tinted, Now in brand, and pins for what
// happens when (lanes and flips come from lib/dayLine.ts, for the width `onWidth` reports). A pin
// opens what it is about; pins with no room on the line (`more`) are listed under it.
export function DayLine({ pins, more = [], now, nowLabel, onWidth }: { pins: DayPin[]; more?: DayPin[]; now: number; nowLabel: string; onWidth?: (px: number) => void }) {
  const hours = [8, 10, 12, 14, 16, 18, 20];
  const line = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = line.current;
    if (!el || !onWidth) return;
    const seen = new ResizeObserver(() => onWidth(el.clientWidth));
    seen.observe(el);
    return () => seen.disconnect();
  }, [onWidth]);
  return (
    <section aria-label="Your day in mail" className="flex flex-col gap-1 rounded-4 border border-border bg-surface px-6 pb-4 pt-4">
      <Text variant="heading" as="h2">Your day in mail</Text>
      <Text variant="small" tone="secondary">Reminders, deadlines, meetings and mail coming back, on the clock.</Text>
      <div className="flex items-center gap-4 pt-2">
        <Icon name="sunrise" size={20} tone="muted" />
        <div ref={line} className="relative h-[112px] flex-1">
          <span className="absolute bottom-[34px] left-0 h-[3px] rounded-pill bg-brand" style={{ width: `${now * 100}%` }} />
          <span className="absolute bottom-[34px] right-0 h-1 rounded-pill bg-subtle" style={{ width: `${(1 - now) * 100}%` }} />
          {hours.map((h, i) => (
            <span key={h} className="absolute bottom-0 -translate-x-1/2 text-small text-muted" style={{ left: `${(i / (hours.length - 1)) * 100}%` }}>{now > (i - 0.4) / 6 && now < (i + 0.4) / 6 ? "" : String(h).padStart(2, "0")}</span>
          ))}
          <span className="absolute bottom-[34px] h-3.5 w-0.5 -translate-x-1/2 bg-brand" style={{ left: `${now * 100}%` }} />
          <span className="absolute bottom-[31px] size-3 -translate-x-1/2 rounded-pill border-2 border-surface bg-brand" style={{ left: `${now * 100}%` }} />
          <span className="absolute bottom-0 -translate-x-1/2 text-label text-brand-text" style={{ left: `${now * 100}%` }}>{nowLabel}</span>
          {pins.map((p) => {
            const top = p.lane === 0 ? 0 : 36;
            return (
              <span key={p.key}>
                <span className={`absolute w-px ${p.past ? "bg-border" : `${stems[p.tone]} opacity-45`}`} style={{ left: `${p.x * 100}%`, top: top + 26, bottom: 36 }} />
                <span className={`absolute bottom-[31px] size-2.5 -translate-x-1/2 rounded-pill border-2 border-surface ${p.past ? "bg-muted" : stems[p.tone]}`} style={{ left: `${p.x * 100}%` }} />
                <PinChip label={p.label} icon={p.icon} tone={p.past ? "past" : p.tone} onClick={p.onClick} style={{ top, ...(p.flip ? { right: `calc(${(1 - p.x) * 100}% - 12px)` } : { left: `calc(${p.x * 100}% - 12px)` }) }} />
              </span>
            );
          })}
        </div>
        <Icon name="moon" size={20} tone="muted" />
      </div>
      {more.length > 0 && (
        <div role="list" aria-label="Also today" className="flex flex-wrap items-center gap-2 pl-9 pt-2">
          <Text variant="small" tone="secondary">Also today</Text>
          {more.map((p) => <span key={p.key} role="listitem" className="flex"><PinChip label={p.label} icon={p.icon} tone={p.past ? "past" : p.tone} onClick={p.onClick} /></span>)}
        </div>
      )}
    </section>
  );
}
