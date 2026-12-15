import { useRef, type KeyboardEvent } from "react";
import { FOCUS } from "./Button";

/** A few views on one track, the chosen one a raised tile (Mail | Calendar, Day … Agenda). A radio
 * group: Tab reaches the chosen option, the arrow keys choose the next one. `wide` fills its container. */
export function SegmentedControl<T extends string>({ label, value, options, onChange, wide }: { label: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; wide?: boolean }) {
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
        return (
          <button key={o.value} type="button" role="radio" aria-checked={on} tabIndex={on ? 0 : -1} onClick={() => onChange(o.value)}
            className={`flex h-8 cursor-pointer items-center justify-center rounded-2 px-3 text-ui ${wide ? "flex-1" : ""} ${on ? "bg-surface text-primary shadow-sm" : "text-secondary hover:text-primary"} ${FOCUS}`}>
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
