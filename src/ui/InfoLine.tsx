import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** A grey bar above a message: an icon, text that wraps in its own column, and actions kept together at the end (Gmail's "Images are not displayed. Display images below"). */
export function InfoLine({ node, children, actions }: { node?: string; children: ReactNode; actions?: ReactNode }) {
  return (
    <div data-node={node} role="status" className="flex w-full items-center gap-3 rounded-3 bg-subtle px-3 py-1.5 text-small text-primary">
      <Icon name="shield-check" size={16} tone="secondary" />
      <div className="flex min-w-0 flex-1 flex-wrap gap-x-2">{children}</div>
      {actions && <div className="flex shrink-0 items-center gap-3">{actions}</div>}
    </div>
  );
}
