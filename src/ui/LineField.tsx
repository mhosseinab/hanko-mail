import { useId } from "react";

/** A field on one line with its label at the left and no box (the composer's Subject). */
export function LineField({ label, value, onChange, placeholder, tall }: { label: string; value: string; onChange: (v: string) => void; placeholder?: string; /** 64 high, as in the narrow composer. */ tall?: boolean }) {
  const id = useId();
  return (
    <div className={`flex ${tall ? "h-16" : "h-[52px]"} w-full items-center gap-2`}>
      <label htmlFor={id} className="w-12 shrink-0 text-small text-secondary">{label}</label>
      <input id={id} value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} className="h-8 min-w-0 flex-1 bg-transparent text-label text-primary outline-none placeholder:text-muted" />
    </div>
  );
}
