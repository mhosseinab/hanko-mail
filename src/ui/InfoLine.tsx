import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** A grey bar above a message (Gmail's "Images are not displayed. Display images below"): an icon, text that wraps in its own column, and actions kept together at the end, or below the text in a tight pane. */
export function InfoLine({ children, actions }: { children: ReactNode; actions?: ReactNode }) {
  return (
    <div role="status" className="flex w-full flex-wrap items-center gap-x-3 gap-y-1 rounded-3 bg-subtle px-3 py-1.5 text-small text-primary">
      <Icon name="shield-check" size={16} tone="secondary" />
      <div className="flex min-w-56 flex-1 flex-wrap gap-x-2">{children}</div>
      {actions && <div className="ml-auto flex shrink-0 items-center gap-3">{actions}</div>}
    </div>
  );
}
