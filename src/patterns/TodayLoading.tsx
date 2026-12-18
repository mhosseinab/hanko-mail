import { Icon } from "../ui/Icon";
import { Text } from "../ui/Text";
import { TodayPanel } from "./TodayPanel";

export function TodayStatus({ label }: { label: string }) {
  return <span role="status" className="inline-flex h-7 items-center gap-1.5 rounded-pill bg-soft px-2.5 text-small text-brand-text">
    <span aria-hidden="true" className="motion-safe:animate-spin"><Icon name="refresh" size={14} tone="brand" /></span>
    {label}
  </span>;
}

export function PendingPanel({ title, rows = 1, failed = false }: { title: string; rows?: number; failed?: boolean }) {
  return <TodayPanel compact title={title}>
    {failed ? <Text tone="secondary" variant="small">Couldn’t load this section.</Text> :
      <div aria-busy="true" aria-label={title} className="flex flex-col gap-3 motion-safe:animate-pulse">
        {Array.from({ length: rows }, (_, i) =>
          <div key={i} aria-hidden="true" className="flex h-5 items-center gap-3">
            {rows > 1 && <span className="size-5 rounded-full bg-subtle" />}
            <span className={i % 2 ? "h-2.5 w-1/3 rounded-pill bg-subtle" : "h-2.5 w-3/5 rounded-pill bg-subtle"} />
          </div>)}
      </div>}
  </TodayPanel>;
}
