import { useId } from "react";

// Two or three choices across the full width, the chosen one raised on white ("Ask/Scope").
interface ScopeSwitchProps<T extends string> {
  name: string;
  value: T;
  /** `title` is the full name for assistive tech, where the label is shortened. */
  options: { value: T; label: string; title?: string }[];
  /** 44 high, for a finger. */
  touch?: boolean;
  onChange: (v: T) => void;
}

export function ScopeSwitch<T extends string>({ name, value, options, touch, onChange }: ScopeSwitchProps<T>) {
  const group = useId();
  return (
    <div role="radiogroup" aria-label={name} className="flex w-full rounded-3 border border-border bg-subtle p-px">
      {options.map((o) => (
        <label key={o.value} className={`relative flex min-w-0 flex-1 cursor-pointer items-center justify-center rounded-2 border px-2 text-small has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus ${touch ? "h-11" : "h-7"} ${o.value === value ? "border-border bg-surface text-primary" : "border-transparent text-secondary hover:text-primary"}`}>
          <input type="radio" name={group} aria-label={o.title} checked={o.value === value} onChange={() => onChange(o.value)} className="sr-only" />
          <span className="truncate">{o.label}</span>
        </label>
      ))}
    </div>
  );
}
