import type { ReactNode } from "react";
import { Avatar } from "../ui/Avatar";

/** A person at the top of the reading pane: a 48 avatar, a 20/28 title and a 12/18 line under it,
 * then their buttons (the Screener's "Kai Nakamura writes to you", frame 9a). Gap 16, buttons 24 below. */
export function PersonHeader({ initials, title, detail, actions }: { initials: string; title: string; detail: string; actions: ReactNode }) {
  return (
    <div className="flex flex-col gap-6">
      <div className="flex items-center gap-4">
        <Avatar initials={initials} size={48} />
        <div className="flex min-w-0 flex-col gap-0.5">
          <h2 className="m-0 truncate text-subject text-primary">{title}</h2>
          <p className="m-0 truncate text-small text-secondary">{detail}</p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">{actions}</div>
    </div>
  );
}
