import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** The six calendar colours (src/design/tokens.css): 0 blue, 1 green, 2 orange, 3 purple, 4 red, 5 teal. */
const HUES = [
  "border-cal-0 checked:bg-cal-0",
  "border-cal-1 checked:bg-cal-1",
  "border-cal-2 checked:bg-cal-2",
  "border-cal-3 checked:bg-cal-3",
  "border-cal-4 checked:bg-cal-4",
  "border-cal-5 checked:bg-cal-5",
];

/** A calendar's name with a tick box in its colour: ticked, its events are shown. 32 high. */
export function CalendarCheckbox({ label, hue, checked, onChange }: { label: string; hue: number; checked: boolean; onChange: (checked: boolean) => void }) {
  return (
    <label className="flex h-8 min-w-0 cursor-pointer items-center gap-3 rounded-2 px-2 hover:bg-subtle">
      <span className="relative inline-flex size-[18px] shrink-0">
        <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)}
          className={`size-full cursor-pointer appearance-none rounded-1 border-2 bg-surface ${HUES[((hue % 6) + 6) % 6]} ${FOCUS}`} />
        {checked && <span className="pointer-events-none absolute inset-0 flex items-center justify-center"><Icon name="check" size={14} tone="on-accent" /></span>}
      </span>
      <span className="min-w-0 flex-1 truncate text-ui text-primary">{label}</span>
    </label>
  );
}
