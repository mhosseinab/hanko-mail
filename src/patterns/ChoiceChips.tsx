import { ChoiceChip } from "../ui/ChoiceChip";
import { Tooltip } from "../ui/Tooltip";

/** One of a few, as chips in a row that wraps (Event / Task, the calendars). An option with `off`
 * cannot be chosen, and says why on hover or focus; `note` describes one to assistive tech. */
export function ChoiceChips<T extends string | number>({ label, options, value, onChange }: {
  label: string;
  options: { value: T; label: string; hue?: number; off?: string; note?: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2">
      {options.map((o) => {
        const chip = <ChoiceChip key={o.value} label={o.label} hue={o.hue} chosen={o.value === value} disabled={!!o.off} note={o.note} onClick={() => onChange(o.value)} />;
        return o.off ? <Tooltip key={o.value} text={o.off}>{chip}</Tooltip> : chip;
      })}
    </div>
  );
}
