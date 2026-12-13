import type { ReactNode } from "react";
import { ProgressBar } from "../ui/ProgressBar";

/** Work in the background: what it is, how far it is, what it means meanwhile, and a button. */
export function ProgressWell({ title, count, value, max, text, quiet, children }: { title: string; /** At the right of the title. */ count?: string; value: number; max: number; text: string; /** It stands still. */ quiet?: boolean; children?: ReactNode }) {
  return (
    <div className="flex w-full flex-col gap-3 rounded-3 bg-ai p-4">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4">
        <span className="text-strong text-primary">{title}</span>
        {count && <span className="text-ui text-secondary">{count}</span>}
      </div>
      <ProgressBar label={title} value={value} max={max} quiet={quiet} />
      <p className="m-0 break-words text-small text-secondary">{text}</p>
      {children && <div className="flex flex-col items-start">{children}</div>}
    </div>
  );
}
