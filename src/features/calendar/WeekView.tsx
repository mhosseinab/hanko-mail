import type { Day } from "../../lib/calendar/dates";
import { calendarRange } from "../../state";
import { EventPopover } from "./EventPopover";
import { TimeGrid } from "./TimeGrid";

/** The week (frame 34): the seven days of the week holding `anchor`, from the locale's first day;
 * the selected event's details float beside it. */
export function WeekView({ anchor }: { anchor: Day }) {
  return (
    <>
      <TimeGrid days={calendarRange("week", anchor).days} />
      <EventPopover view="Week" />
    </>
  );
}
