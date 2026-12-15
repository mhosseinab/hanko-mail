import { forwardRef, type KeyboardEvent, type ReactNode } from "react";
import { Avatar } from "../ui/Avatar";
import { Text } from "../ui/Text";

/** The event details (frame 35): a 360-wide bordered panel beside the day, or, `bare`, the same
 * content inside a popover. It takes the focus when it opens (tabIndex -1), and shows the shared
 * focus outline when the keyboard brought it there. */
export const EventPanel = forwardRef<HTMLElement, { label: string; bare?: boolean; onKeyDown?: (e: KeyboardEvent) => void; children: ReactNode }>(
  function EventPanel({ label, bare, onKeyDown, children }, ref) {
    const frame = bare ? "w-full p-3" : "h-full w-[360px] shrink-0 overflow-y-auto rounded-4 border border-border bg-surface p-5";
    return (
      <section ref={ref} aria-label={label} tabIndex={-1} onKeyDown={onKeyDown} className={`flex min-h-0 flex-col gap-5 ${frame}`}>
        {children}
      </section>
    );
  },
);

/** A part of the panel under its caption: "GUESTS · 3 yes, 1 awaiting", "GOING?", "RELATED MAIL". */
export function PanelSection({ label, caption, children }: { label: string; caption: string; children: ReactNode }) {
  return (
    <section aria-label={label} className="flex flex-col gap-2">
      <Text variant="caption" tone="muted" as="h3">{caption}</Text>
      {children}
    </section>
  );
}

/** The guests, one under another. */
export function GuestList({ children }: { children: ReactNode }) {
  return <ul className="m-0 flex list-none flex-col gap-2 p-0">{children}</ul>;
}

/** One guest ("Guest"): initials and the name with what they answered, on a grey pill 36 high. */
export function GuestChip({ initials, text }: { initials: string; text: string }) {
  return (
    <li className="flex h-9 min-w-0 items-center gap-2 rounded-pill bg-subtle pl-1.5 pr-3">
      <Avatar initials={initials} size={24} />
      <Text truncate>{text}</Text>
    </li>
  );
}
