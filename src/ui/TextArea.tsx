import { useId } from "react";

/** Several lines of plain text in a box (About you, 14:1721), optionally with a label above. */
export function TextArea({ label, hideLabel, value, onChange, rows = 3, placeholder, node }: { label: string; hideLabel?: boolean; value: string; onChange: (v: string) => void; rows?: number; placeholder?: string; node?: string }) {
  const id = useId();
  return (
    <div className="flex w-full flex-col gap-1">
      <label htmlFor={id} className={hideLabel ? "sr-only" : "text-small text-secondary"}>{label}</label>
      <textarea
        id={id}
        data-node={node}
        rows={rows}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
        className="w-full resize-y rounded-4 border border-border bg-surface px-5 py-[17px] text-body text-primary outline-none placeholder:text-muted focus:border-brand"
      />
    </div>
  );
}
