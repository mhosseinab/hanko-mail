import { FOCUS } from "./Button";

/** A few choices that all fit, shown at once: the chosen one tinted, the rest quiet text.
 * `small`: 24 high in small type (under a field); otherwise 32 high at the ui size (a filter bar). */
export function Segmented<T extends string>({ name, value, options, onChange, small }: { name: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; small?: boolean }) {
  const size = small ? "h-6 rounded-2 px-2 text-small" : "h-8 rounded-3 px-2.5 text-ui";
  return (
    <div role="radiogroup" aria-label={name} className="flex items-center">
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}
          className={`flex cursor-pointer items-center ${size} ${o.value === value ? "bg-soft text-brand-text" : "text-secondary hover:text-primary"} ${FOCUS}`}>
          {o.label}
        </button>
      ))}
    </div>
  );
}
