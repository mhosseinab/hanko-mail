import type { ReactNode } from "react";
import { useApp } from "../../state";
import { WorkButton } from "../../ui/WorkButton";
import { workName } from "../../ui/WorkLine";
import { IDLE, useWork } from "./useWork";
import { WorkPopover } from "./WorkPopover";

/** Background work in a top bar, where the navigation and its foot are not on screen: a ring, only while there is work or its list is open. */
export function WorkSign({ size = 44 }: { size?: 40 | 44 }) {
  const work = useWork();
  const { items, said, open } = work;
  const first = items[0];
  // Without a ring it takes no room in its bar, not even a gap.
  return (
    <div ref={work.anchor} {...work.focus} className={first || open ? "relative flex shrink-0" : "absolute"}>
      <span role="status" className="sr-only">{first && said}</span>
      {(first || open) && <WorkButton label={first ? workName(first.title, first.count, items.length - 1) : IDLE} done={!first} size={size} expanded={open} onClick={work.toggle} />}
      <WorkPopover work={work} placement="bottom-end" />
    </div>
  );
}

/** A narrow page without a top bar: the ring stands in its top right corner, in the page's margin, and stays there as the page scrolls. */
export function WorkCorner({ children }: { children: ReactNode }) {
  const narrow = useApp((s) => s.narrow);
  return (
    <div className="relative flex size-full min-h-0">
      {narrow && <div className="absolute right-0 top-0 z-10"><WorkSign size={40} /></div>}
      {children}
    </div>
  );
}
