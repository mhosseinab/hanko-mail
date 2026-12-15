import { useRef, type KeyboardEvent, type ReactNode } from "react";
import { FOCUS } from "./Button";

/** A few views on one track, the chosen one a raised tile (Mail | Calendar, Day … Agenda). A radio
 * group: Tab reaches the chosen option, the arrow keys choose the next one. `wide` fills its container.
 * `extra` puts a small button at an option's end, shown on hover or focus (the Calendar tab's +). */
export function SegmentedControl<T extends string>({ label, value, options, onChange, wide, extra }: { label: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; wide?: boolean; extra?: { value: T; node: ReactNode } }) {
  const track = useRef<HTMLDivElement>(null);
  const move = (e: KeyboardEvent) => {
    const by = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!by) return;
    e.preventDefault();
    const at = (options.findIndex((o) => o.value === value) + by + options.length) % options.length;
    onChange(options[at].value);
    track.current?.querySelectorAll<HTMLElement>("[role=radio]")[at]?.focus();
  };
  return (
    <div ref={track} role="radiogroup" aria-label={label} onKeyDown={move} className={`flex h-9 shrink-0 items-center gap-0.5 rounded-3 bg-subtle p-0.5 ${wide ? "w-full" : ""}`}>
      {options.map((o) => {
        const on = o.value === value;
        const more = extra?.value === o.value ? extra.node : null;
        const radio = (
          <button key={o.value} type="button" role="radio" aria-checked={on} tabIndex={on ? 0 : -1} onClick={() => onChange(o.value)}
            className={`flex h-8 cursor-pointer items-center justify-center rounded-2 px-3 text-ui ${wide || more ? "flex-1" : ""} ${more ? "group-hover:pr-9 group-focus-within:pr-9" : ""} ${on ? "bg-surface text-primary shadow-sm" : "text-secondary hover:text-primary"} ${FOCUS}`}>
            {o.label}
          </button>
        );
        if (!more) return radio;
        return (
          <div key={o.value} className={`group relative flex ${wide ? "flex-[1.4]" : ""}`}>
            {radio}
            <span className="absolute right-1.5 top-1/2 flex -translate-y-1/2 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100">{more}</span>
          </div>
        );
      })}
    </div>
  );
}
