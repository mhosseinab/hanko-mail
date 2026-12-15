import type { ReactNode } from "react";
import { Avatar } from "../ui/Avatar";
import { Text } from "../ui/Text";

const DOTS = ["bg-cal-0", "bg-cal-1", "bg-cal-2", "bg-cal-3", "bg-cal-4", "bg-cal-5"];
const dot = (hue: number) => DOTS[((hue % 6) + 6) % 6];

/** The event's summary (frame 36a) or, with `aside`, its full details (frame 36b). The summary: a
 * row with `start` (the calendar) and the tools, the details in a middle that scrolls only when the
 * card would not fit, and "Going?" under them, 20 in from the sides. The full details: a toolbar
 * with a line under it, what the event is on the left and who comes on the right. It takes the focus
 * when Tab enters it (tabIndex -1), and shows the shared focus outline then. */
export function EventPanel({ label, start, toolbar, footer, aside, children }: { label: string; start?: ReactNode; toolbar: ReactNode; footer?: ReactNode; aside?: ReactNode; children: ReactNode }) {
  if (!aside) {
    return (
      <section aria-label={label} tabIndex={-1} className="flex min-h-0 flex-col">
        <div className="flex items-center justify-between gap-3 px-5 pt-4">
          <div className="min-w-0">{start}</div>
          <div className="flex shrink-0 items-center gap-1.5">{toolbar}</div>
        </div>
        <div data-scroll="" className="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-5 pb-4 pt-3">{children}</div>
        {footer && <div className="px-5 pb-4">{footer}</div>}
      </section>
    );
  }
  return (
    <section aria-label={label} tabIndex={-1} className="flex min-h-0 flex-col">
      <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex min-w-0 items-center gap-2">{start}</div>
        <div className="flex shrink-0 items-center gap-2">{toolbar}</div>
      </div>
      <div className="flex min-h-0 flex-1">
        <div data-scroll="" className="flex min-w-0 flex-1 flex-col gap-4 overflow-y-auto px-5 py-6">{children}</div>
        <div className="flex w-80 shrink-0 flex-col gap-5 overflow-y-auto border-l border-border bg-subtle p-4">{aside}</div>
      </div>
    </section>
  );
}

/** The calendar the event is on: a dot in its colour, then "Work · Microsoft". */
export function CalendarLabel({ hue, text }: { hue: number; text: string }) {
  return (
    <span className="flex min-w-0 items-center gap-2">
      <span aria-hidden="true" className={`size-2 shrink-0 rounded-pill ${dot(hue)}`} />
      <Text variant="small" tone="secondary" truncate>{text}</Text>
    </span>
  );
}

/** The event's title, which wraps: 20 in the summary, 24 in the full details. */
export function EventTitle({ large, children }: { large?: boolean; children: ReactNode }) {
  return <Text variant={large ? "title" : "subject"} as="h2">{children}</Text>;
}

/** The video call on a grey card: what it is, where it leads, and Join at the end. */
export function MeetingCard({ name, detail, warning, join }: { name: string; detail: string; warning?: string; join: ReactNode }) {
  return (
    <div role="group" aria-label={name} className="flex flex-col gap-2 rounded-3 bg-subtle px-3 py-2.5">
      <div className="flex items-center gap-3">
        <div className="flex min-w-0 flex-1 flex-col">
          <Text variant="label">{name}</Text>
          <Text variant="small" tone="secondary" truncate>{detail}</Text>
        </div>
        {join}
      </div>
      {warning && <Text variant="small" tone="danger">{warning}</Text>}
    </div>
  );
}

/** Someone with their initials in a coloured circle, their name, and a line under it. */
export function PersonRow({ initials, hue, name, detail }: { initials: string; hue: number; name: string; detail: string }) {
  return (
    <div className="flex min-w-0 items-center gap-2.5">
      <Avatar initials={initials} hue={hue} size={32} />
      <div className="flex min-w-0 flex-col">
        <Text variant="label" truncate>{name}</Text>
        <Text variant="small" tone="secondary" truncate>{detail}</Text>
      </div>
    </div>
  );
}

/** A label 96 wide and its value: "When  Wed, 16 Dec 2026 · 15:00 – 16:00". */
export function FactRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex gap-4">
      <span className="w-24 shrink-0"><Text tone="secondary">{label}</Text></span>
      <Text>{children}</Text>
    </div>
  );
}

/** A part of the panel under its caption: "Guests · 3", "Organiser", "Related mail"; `card` draws
 * it on a white card with a border (the description). */
export function PanelSection({ label, caption, card, children }: { label: string; caption: string; card?: boolean; children: ReactNode }) {
  return (
    <section aria-label={label} className={`flex flex-col gap-2 ${card ? "rounded-4 border border-border bg-surface p-4" : ""}`}>
      <Text variant={card ? "caption" : "small"} tone={card ? "muted" : "secondary"} as="h3">{caption}</Text>
      {children}
    </section>
  );
}
