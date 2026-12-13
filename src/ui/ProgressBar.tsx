/** A thin bar for something whose length is known. */
export function ProgressBar({ label, value, max, quiet }: { label: string; value: number; max: number; /** Standing still: without the brand colour. */ quiet?: boolean }) {
  return (
    <div role="progressbar" aria-label={label} aria-valuenow={value} aria-valuemin={0} aria-valuemax={max} className="h-1 w-full overflow-hidden rounded-pill bg-border">
      <div className={`h-full rounded-pill ${quiet ? "bg-muted" : "bg-brand"}`} style={{ width: `${max ? Math.min(100, (value / max) * 100) : 0}%` }} />
    </div>
  );
}
