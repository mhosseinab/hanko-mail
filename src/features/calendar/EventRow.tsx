import type { ReactNode } from "react";
import { Icon, type IconName } from "../../ui/Icon";

/** One line of the event form (frame 37): its icon at the left, level with the first control. */
export function EventRow({ icon, children }: { icon: IconName; children: ReactNode }) {
  return (
    <div className="flex w-full gap-3">
      <span className="flex h-10 shrink-0 items-center"><Icon name={icon} size={18} tone="secondary" /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">{children}</div>
    </div>
  );
}
