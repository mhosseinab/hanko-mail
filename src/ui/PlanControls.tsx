import { Icon } from "./Icon";

export function TaskCircle({ title, done, onClick }: { title: string; done: boolean; onClick: () => void }) {
  return <button type="button" aria-pressed={done} aria-label={`${done ? "Reopen" : "Complete"} ${title}`} onClick={onClick}
    className="grid size-5 shrink-0 cursor-pointer place-items-center rounded-pill border border-border hover:border-brand aria-pressed:border-success aria-pressed:text-success">
    {done && <Icon name="check" size={14} />}
  </button>;
}

export function PlanProgress({ done, total }: { done: number; total: number }) {
  return <div className="flex items-center gap-2 text-small text-secondary">
    <div className="h-1.5 w-20 overflow-hidden rounded-pill bg-subtle">
      <div className="h-full bg-brand" style={{ width: `${total ? done / total * 100 : 0}%` }} />
    </div>{done} of {total} done
  </div>;
}
