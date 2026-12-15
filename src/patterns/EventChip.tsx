import { EventButton } from "../ui/EventButton";

/** An event in a month cell: "09:30 Standup", or the title alone for an all-day event, which can
 * span `span` days of the week row from the cell it starts in. */
export function EventChip({ hue, title, time, label, span = 1, selected, muted, before, after, focusable, onClick }: {
  hue: number; title: string; time?: string; label: string; span?: number; selected?: boolean; muted?: boolean; before?: boolean; after?: boolean; focusable?: boolean; onClick: () => void;
}) {
  // Across the cells' padding (6 px each side) and the line between them.
  const width = span > 1 ? { width: `calc(${span} * 100% + ${(span - 1) * 13}px)` } : undefined;
  return (
    <span className={`relative z-[1] flex min-w-0 ${span > 1 ? "shrink-0" : "w-full"}`} style={width}>
      <EventButton hue={hue} label={label} selected={selected} muted={muted} before={before} after={after} focusable={focusable} onClick={onClick}>
        {time && <span className="shrink-0 tabular-nums">{time}</span>}
        <span className="min-w-0 truncate">{title}</span>
      </EventButton>
    </span>
  );
}
