import { useId } from "react";
import { Tag } from "./Tag";

// One of a few ways, each a card with what it means; the chosen one is tinted ("Choice card").
interface ChoiceCardsProps<T extends string> {
  name: string;
  value: T;
  options: { value: T; title: string; badge?: string; meta: string; text: string }[];
  /** One below the other, for narrow layouts. */
  stacked?: boolean;
  onChange: (v: T) => void;
}

export function ChoiceCards<T extends string>({ name, value, options, stacked, onChange }: ChoiceCardsProps<T>) {
  const id = useId();
  return (
    <div role="radiogroup" aria-label={name} className={`grid w-full gap-3 ${stacked ? "grid-cols-1" : "grid-cols-2"}`}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <label key={o.value} className={`relative flex min-w-0 cursor-pointer items-start gap-3 rounded-4 border p-4 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus ${on ? "border-brand bg-ai" : "border-border bg-surface hover:bg-subtle"}`}>
            <input type="radio" name={id} checked={on} autoFocus={on} onChange={() => onChange(o.value)} aria-labelledby={`${id}-${o.value}`} aria-describedby={`${id}-${o.value}-text`} className="absolute inset-0 size-full cursor-pointer opacity-0" />
            <span aria-hidden="true" className={`mt-px inline-flex size-[18px] shrink-0 rounded-pill bg-surface ${on ? "border-[5px] border-brand" : "border-[1.5px] border-muted"}`} />
            <span className="flex min-w-0 flex-1 flex-col gap-1">
              <span className="flex min-h-6 flex-wrap items-center gap-2">
                <span id={`${id}-${o.value}`} className="text-strong text-primary">{o.title}</span>
                {o.badge && <Tag tone="success">{o.badge}</Tag>}
              </span>
              <span id={`${id}-${o.value}-text`} className="flex flex-col gap-1">
                <span className="text-small text-secondary">{o.meta}</span>
                <span className="text-ui text-secondary">{o.text}</span>
              </span>
            </span>
          </label>
        );
      })}
    </div>
  );
}
