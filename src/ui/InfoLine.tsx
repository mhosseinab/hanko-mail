import type { ReactNode } from "react";

/** A quiet line of small grey text above a message, with link actions inline (Gmail's "Images are not displayed. Display images below"). */
export function InfoLine({ node, children }: { node?: string; children: ReactNode }) {
  return (
    <div data-node={node} role="status" className="flex w-full flex-wrap items-center gap-x-2 gap-y-1 text-small text-secondary">
      {children}
    </div>
  );
}
