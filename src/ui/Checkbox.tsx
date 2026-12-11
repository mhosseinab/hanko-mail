import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A tick box (Figma 7:342 "Select messages": 18 px, radius 4, bordered). `mixed`: some but not all
 * are ticked (11:1232), drawn as a bar; a click then ticks all. */
export function Checkbox({ checked, mixed, onChange, label, node }: { checked: boolean; mixed?: boolean; onChange: (checked: boolean) => void; label: string; node?: string }) {
  const on = checked || mixed;
  return (
    <label data-node={node} className="relative inline-flex size-[18px] shrink-0 cursor-pointer">
      <input
        type="checkbox"
        aria-label={label}
        aria-checked={mixed && !checked ? "mixed" : checked}
        checked={checked}
        onChange={(e) => onChange(mixed && !checked ? true : e.target.checked)}
        className={`peer size-full cursor-pointer appearance-none rounded-1 border ${on ? "border-brand bg-brand" : "border-border bg-surface"} ${FOCUS}`}
      />
      <span className={`pointer-events-none absolute inset-0 items-center justify-center ${on ? "flex" : "hidden"}`}>
        {checked ? <Icon name="check" size={14} tone="on-accent" /> : <span className="h-0.5 w-2.5 rounded-pill bg-on-accent" />}
      </span>
    </label>
  );
}
