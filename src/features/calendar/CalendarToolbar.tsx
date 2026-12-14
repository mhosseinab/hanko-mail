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

/** Today, previous and next, the range's title, Refresh (new events from the servers), and Day | Week | Month | Agenda; a narrow window has no switch. */
export function CalendarToolbar({ mode, anchor, narrow }: { mode: CalendarMode; anchor: string; narrow?: boolean }) {
  const agendaDays = useApp((s) => s.agendaDays);
  const { calendarToday, stepCalendar, setCalendarMode, refreshCalendars } = useApp.getState();
  return (
    <div role="toolbar" aria-label="Calendar" className="flex min-h-[72px] shrink-0 flex-wrap items-center gap-2 px-6 py-4">
      <Button size={40} onClick={calendarToday}>Today</Button>
      <IconButton icon="chevron-left" label="Previous" onClick={() => stepCalendar(-1)} />
      <IconButton icon="chevron-right" label="Next" onClick={() => stepCalendar(1)} />
      {/* The title is never cut: when it does not fit, the view switch goes to a row of its own; a
          narrow window, with no switch, wraps it. */}
      <span className={`flex-1 pl-2 ${narrow ? "min-w-0" : "whitespace-nowrap"}`}><Text variant="title" as="h2">{calendarRange(mode, anchor, undefined, agendaDays).title}</Text></span>
      <IconButton icon="refresh" label="Refresh" onClick={() => void refreshCalendars(null)} />
      {!narrow && <SegmentedControl label="View" value={mode} options={MODES} onChange={setCalendarMode} />}
    </div>
  );
}
