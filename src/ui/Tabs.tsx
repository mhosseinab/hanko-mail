import { FOCUS } from "./Button";

// One of a few views (Figma 41:4097 / 41:4099 pills; the AI settings tabs 13:1462 are buttons, the current one AI-tinted).
interface TabsProps<T extends string> {
  tabs: { value: T; label: string; node?: string }[];
  value: T;
  onChange: (value: T) => void;
  /** The accessible name of the tab list. */
  label: string;
  look?: keyof typeof looks;
  node?: string;
}

const looks = {
  pill: { base: "h-7 rounded-pill px-3", on: "bg-soft text-brand-text", off: "border border-border text-secondary hover:bg-subtle" },
  /** The pills at touch size (the narrow source, 43:4617): 36 high, padding 16. */
  tall: { base: "h-9 rounded-pill px-4", on: "bg-soft text-brand-text", off: "border border-border text-secondary hover:bg-subtle" },
  button: { base: "h-9.5 rounded-3 px-3.5", on: "bg-ai text-ai-ink", off: "text-secondary hover:bg-subtle" },
  /** The list filters (7:341): small text, the current one on the selected tint. */
  filter: { base: "rounded-2", on: "h-[26px] bg-selected px-2 text-brand-text", off: "h-[18px] text-secondary hover:text-primary" },
};

export function Tabs<T extends string>({ tabs, value, onChange, label, look = "pill", node }: TabsProps<T>) {
  const l = looks[look];
  const move = (by: number) => {
    const at = tabs.findIndex((t) => t.value === value);
    onChange(tabs[(at + by + tabs.length) % tabs.length].value);
  };
  return (
    <div data-node={node} role="tablist" aria-label={label} className={`flex items-center gap-2 ${look === "button" ? "h-[42px]" : ""}`} onKeyDown={(e) => (e.key === "ArrowRight" ? move(1) : e.key === "ArrowLeft" ? move(-1) : undefined)}>
      {tabs.map((t) => (
        <button
          key={t.value}
          data-node={t.node}
          type="button"
          role="tab"
          aria-selected={t.value === value}
          tabIndex={t.value === value ? 0 : -1}
          onClick={() => onChange(t.value)}
          className={`inline-flex cursor-pointer items-center ${look === "filter" ? "text-small" : "text-label"} ${l.base} ${t.value === value ? l.on : l.off} ${FOCUS}`}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}
