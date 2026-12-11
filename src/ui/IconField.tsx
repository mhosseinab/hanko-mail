import { Icon, type IconName } from "./Icon";

/** A boxed input with an icon before it and no drawn label (the emoji search, the link pop-over,
 * the history's search). `round`: the pill shape. */
export function IconField({ icon, label, value, onChange, placeholder = label, type = "text", autoFocus, onEnter, round }: { icon: IconName; label: string; value: string; onChange: (v: string) => void; placeholder?: string; type?: "text" | "search"; autoFocus?: boolean; onEnter?: () => void; round?: boolean }) {
  return (
    <label className={`flex h-10 min-w-0 flex-1 items-center gap-2 border border-border px-3 focus-within:border-2 focus-within:border-brand ${round ? "rounded-[20px]" : "rounded-3"}`}>
      <Icon name={icon} size={16} tone="muted" />
      <input type={type} aria-label={label} placeholder={placeholder} value={value} autoFocus={autoFocus} onChange={(e) => onChange(e.target.value)} onKeyDown={(e) => e.key === "Enter" && onEnter?.()}
        className="min-w-0 flex-1 bg-transparent text-ui text-primary outline-none placeholder:text-muted" />
    </label>
  );
}
