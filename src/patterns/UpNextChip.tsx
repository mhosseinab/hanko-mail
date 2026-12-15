import { CardButton } from "../ui/CardButton";
import { Tag } from "../ui/Tag";
import { Text } from "../ui/Text";

/** The six calendar colours, solid, for the calendar's dot. */
const DOTS = ["bg-cal-0", "bg-cal-1", "bg-cal-2", "bg-cal-3", "bg-cal-4", "bg-cal-5"];

/** One event in the mail's Up next bar ("Up next chip", frame 38a): the day, the calendar's colour,
 * the time, the title and where it happens, on one line. A list item; a press opens the event. */
export function UpNextChip({ day, hue, time, title, where, onOpen }: {
  day: string; hue: number; time: string; title: string; /** "Video call" or the place; empty for neither. */ where: string; onOpen: () => void;
}) {
  return (
    <li className="flex min-w-0">
      <CardButton chip label={`${title}, ${day}, ${time}${where ? `, ${where}` : ""}`} pressed={false} onClick={onOpen}>
        <Tag tone="brand" pill>{day}</Tag>
        <span aria-hidden="true" className={`size-2 shrink-0 rounded-pill ${DOTS[((hue % 6) + 6) % 6]}`} />
        <span className="shrink-0"><Text variant="label" tone="secondary">{time}</Text></span>
        <Text variant="strong" truncate>{title}</Text>
        {where && <span className="hidden min-w-0 xl:flex"><Text variant="small" tone="muted" truncate>· {where}</Text></span>}
      </CardButton>
    </li>
  );
}
