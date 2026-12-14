import { useEffect, useRef } from "react";
import { shownCalendarMode, useApp } from "../../state";
import { AgendaView } from "./AgendaView";
import { CalendarToolbar } from "./CalendarToolbar";
import { DayView } from "./DayView";
import { EventDialog } from "./EventDialog";
import { MonthView } from "./MonthView";
import { WeekView } from "./WeekView";

const NAMES = { day: "Day", week: "Week", month: "Month", agenda: "Agenda" } as const;

/** The calendar in the main area: the toolbar over the view of the chosen mode, or the agenda only
 * in a narrow window; widening brings back the chosen mode, which the narrow window leaves alone.
 * The event dialog opens over it. */
export function CalendarView() {
  const mode = useApp(shownCalendarMode);
  const anchor = useApp((s) => s.calendarAnchor);
  const narrow = useApp((s) => s.narrow);
  useEffect(() => void useApp.getState().openCalendar(), []);
  // The window went narrow or wide: list the range now shown, unless the agenda was chosen anyway.
  const wasNarrow = useRef(narrow);
  useEffect(() => {
    if (wasNarrow.current === narrow) return;
    wasNarrow.current = narrow;
    if (useApp.getState().calendarMode !== "agenda") void useApp.getState().loadEvents();
  }, [narrow]);
  if (!anchor) return null;
  return (
    <div className="flex size-full min-h-0 flex-col">
      <CalendarToolbar mode={mode} anchor={anchor} narrow={narrow} />
      <div role="region" aria-label={`${NAMES[mode]} view`} className="min-h-0 flex-1 overflow-auto px-6 pb-6">
        {mode === "month" && <MonthView anchor={anchor} />}
        {mode === "week" && <WeekView anchor={anchor} />}
        {mode === "day" && <DayView anchor={anchor} />}
        {mode === "agenda" && <AgendaView anchor={anchor} />}
      </div>
      <EventDialog />
    </div>
  );
}
