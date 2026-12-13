import { useEffect, useRef } from "react";
import { FOCUS } from "../ui/Button";
import { ProgressBar } from "../ui/ProgressBar";
import { Spinner } from "../ui/Spinner";
import { Text } from "../ui/Text";

interface WorkItem {
  title: string;
  count?: string;
  value: number;
  /** 0 while it is not known how much there is. */
  max: number;
}

/** All that goes on in the background, each with how far it is. It takes the focus, so that it is read out when it opens. */
export function WorkList({ title, items, none }: { title: string; items: WorkItem[]; /** What it says once all of it is done. */ none: string }) {
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => list.current?.focus({ preventScroll: true }), []);
  return (
    // The arrows move between the rows of the navigation this opens from, not while it has the focus.
    <div className="flex flex-col" onKeyDown={(e) => e.stopPropagation()}>
      <div className="flex h-9 shrink-0 items-center px-3"><Text variant="strong" as="h2">{title}</Text></div>
      <ul ref={list} tabIndex={-1} aria-label={title} className={`m-0 flex list-none flex-col rounded-3 p-0 ${FOCUS}`}>
        {items.map((w, i) => (
          // Two accounts may have the same name.
          <li key={i} className="flex flex-col gap-2 px-3 py-2">
            <span className="flex items-center gap-2">
              <Spinner />
              <span className="flex min-w-0 flex-1"><Text truncate>{w.title}</Text></span>
            </span>
            {/* On its own row, so that it never cuts the title. */}
            {w.count && <span className="flex pl-[22px]"><Text variant="small" tone="secondary">{w.count}</Text></span>}
            {w.max > 0 && <ProgressBar label={w.title} value={w.value} max={w.max} />}
          </li>
        ))}
        {!items.length && <li className="px-3 py-2"><Text tone="secondary">{none}</Text></li>}
      </ul>
    </div>
  );
}
