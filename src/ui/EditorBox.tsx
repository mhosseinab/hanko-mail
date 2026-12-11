import type { ReactNode } from "react";

/** A labelled box around formatted text, its tools on a line above the text (the signature, 28:2283). */
export function EditorBox({ label, tools, children }: { label: string; tools: ReactNode; children: ReactNode }) {
  return (
    <div role="group" aria-label={label} className="flex w-full flex-col gap-1">
      <span className="text-small text-secondary">{label}</span>
      <div className="flex min-h-[150px] flex-col gap-3 rounded-3 border border-border bg-surface px-4 pb-4 pt-3">
        <div role="toolbar" aria-label="Formatting" className="flex h-7 items-center gap-4 border-b border-border pb-3">
          {tools}
        </div>
        {children}
      </div>
    </div>
  );
}
