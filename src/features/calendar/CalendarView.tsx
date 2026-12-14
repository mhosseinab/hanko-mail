import { useEffect } from "react";
import { useApp } from "../../state";
import { CalendarToolbar } from "./CalendarToolbar";
import { DayView } from "./DayView";
import { MonthView } from "./MonthView";
import { WeekView } from "./WeekView";

const NAMES = { day: "Day", week: "Week", month: "Month", agenda: "Agenda" } as const;

/** The calendar in the main area: the toolbar over the view of the chosen mode. */
export function CalendarView() {
  const mode = useApp((s) => s.calendarMode);
  const anchor = useApp((s) => s.calendarAnchor);
  useEffect(() => void useApp.getState().openCalendar(), []);
  if (!anchor) return null;
  return (
    <div className="flex size-full min-h-0 flex-col">
      <CalendarToolbar mode={mode} anchor={anchor} />
      <div role="region" aria-label={`${NAMES[mode]} view`} className="min-h-0 flex-1 overflow-auto px-6 pb-6">
        {mode === "month" && <MonthView anchor={anchor} />}
        {mode === "week" && <WeekView anchor={anchor} />}
        {mode === "day" && <DayView anchor={anchor} />}
      </div>
    </div>
  );
}
