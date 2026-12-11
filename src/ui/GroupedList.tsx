import type { ReactNode } from "react";
import { FOCUS } from "./Button";

// A bordered list in groups whose bar and group headings stay in view as it scrolls (the AI
// request history). The bar sticks 32 above the scroller's top, as SettingsView pads 32.

export function ListFrame({ children }: { children: ReactNode }) {
  return <div className="rounded-4 border border-border bg-surface">{children}</div>;
}

export function ListBar({ children }: { children: ReactNode }) {
  return <div className="sticky -top-8 z-10 flex items-center gap-3 rounded-t-4 border-b border-border bg-surface p-3">{children}</div>;
}

/** A group's heading row, sticking under the bar. */
export function GroupHeading({ text }: { text: string }) {
  return (
    <li role="presentation" className="sticky top-[33px]">
      <h3 className="m-0 flex h-8 items-center bg-subtle px-5 text-small font-medium text-secondary">{text}</h3>
    </li>
  );
}

/** One row, 48 high; a button when it opens something. */
export function GroupRow({ onClick, children }: { onClick?: () => void; children: ReactNode }) {
  const row = "flex h-12 w-full items-center gap-3 border-b border-border pl-5 pr-4 text-left";
  return (
    <li>
      {onClick
        ? <button type="button" onClick={onClick} className={`${row} cursor-pointer hover:bg-subtle ${FOCUS}`}>{children}</button>
        : <div className={row}>{children}</div>}
    </li>
  );
}
