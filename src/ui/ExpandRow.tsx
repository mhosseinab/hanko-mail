import type { ReactNode } from "react";
import { FOCUS } from "./Button";

/** A whole row that opens what belongs under it, such as an earlier message. Nothing in the row may be clickable itself. */
export function ExpandRow({ expanded, onToggle, children }: { expanded: boolean; onToggle: () => void; children: ReactNode }) {
  return (
    <button type="button" aria-expanded={expanded} onClick={onToggle} className={`-m-2 block w-[calc(100%+1rem)] cursor-pointer rounded-3 p-2 text-left hover:bg-subtle ${FOCUS}`}>
      {children}
    </button>
  );
}
