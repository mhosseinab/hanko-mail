import { useId } from "react";

/** A field on one line with its label at the left and no box (the composer's Subject, 10:819). */
export function LineField({ label, value, onChange, placeholder, node, tall }: { label: string; value: string; onChange: (v: string) => void; placeholder?: string; node?: string; /** 64 high, as in the narrow composer (R04, 15:1996). */ tall?: boolean }) {
  const id = useId();
  return (
    <div data-node={node} className={`flex ${tall ? "h-16" : "h-[52px]"} w-full items-center gap-2`}>
      <label htmlFor={id} className="w-12 shrink-0 text-small text-secondary">{label}</label>
      <input id={id} value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} className="h-8 min-w-0 flex-1 bg-transparent text-label text-primary outline-none placeholder:text-muted" />
    </div>
  );
}
