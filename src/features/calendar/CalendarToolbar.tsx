import { calendarRange, useApp, type CalendarMode } from "../../state";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { Text } from "../../ui/Text";

const MODES: { value: CalendarMode; label: string }[] = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "month", label: "Month" },
  { value: "agenda", label: "Agenda" },
];

/** Today, previous and next, the range's title, and Day | Week | Month | Agenda. */
export function CalendarToolbar({ mode, anchor }: { mode: CalendarMode; anchor: string }) {
  const { calendarToday, stepCalendar, setCalendarMode } = useApp.getState();
  return (
    <div role="toolbar" aria-label="Calendar" className="flex min-h-[72px] shrink-0 flex-wrap items-center gap-2 px-6 py-4">
      <Button size={40} onClick={calendarToday}>Today</Button>
      <IconButton icon="chevron-left" label="Previous" onClick={() => stepCalendar(-1)} />
      <IconButton icon="chevron-right" label="Next" onClick={() => stepCalendar(1)} />
      {/* The title is never cut: when it does not fit, the view switch goes to a row of its own. */}
      <span className="flex-1 whitespace-nowrap pl-2"><Text variant="title" as="h2">{calendarRange(mode, anchor).title}</Text></span>
      <SegmentedControl label="View" value={mode} options={MODES} onChange={setCalendarMode} />
    </div>
  );
}
