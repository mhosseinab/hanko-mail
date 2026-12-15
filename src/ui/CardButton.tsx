import type { ReactNode } from "react";
import { FOCUS } from "./Button";

/** A card that opens something when pressed: the surface, a border that darkens on hover, and
 * `label` as its name for assistive tech; `pressed` while what it opened is open. Its content is laid out by the caller. */
export function CardButton({ label, pressed, onClick, children }: { label: string; pressed: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" aria-label={label} aria-pressed={pressed} onClick={onClick}
      className={`flex w-full min-w-0 cursor-pointer flex-col gap-1.5 rounded-4 border border-border bg-surface px-4 py-3 text-left hover:bg-subtle ${FOCUS}`}>
      {children}
    </button>
  );
}
