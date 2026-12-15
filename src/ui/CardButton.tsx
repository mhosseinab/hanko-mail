import type { ReactNode } from "react";
import { FOCUS } from "./Button";

/** A card that opens something when pressed: the surface, a border that darkens on hover, and
 * `label` as its name for assistive tech; `pressed` while what it opened is open. Its content is laid out by the caller. */
export function CardButton({ label, pressed, chip, onClick, children }: { label: string; pressed: boolean; /** One line, as wide as its content (the mail's Up next). */ chip?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" aria-label={label} aria-pressed={pressed} onClick={onClick}
      className={`flex min-w-0 cursor-pointer border border-border bg-surface text-left hover:bg-subtle ${chip ? "items-center gap-2 rounded-3 py-2 pl-3 pr-3.5" : "w-full flex-col gap-1.5 rounded-4 px-4 py-3"} ${FOCUS}`}>
      {children}
    </button>
  );
}
