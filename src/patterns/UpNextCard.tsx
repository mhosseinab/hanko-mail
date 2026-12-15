import { CardButton } from "../ui/CardButton";
import { Icon } from "../ui/Icon";
import { Tag } from "../ui/Tag";
import { Text } from "../ui/Text";

/** The six calendar colours, solid, for the calendar's dot. */
const DOTS = ["bg-cal-0", "bg-cal-1", "bg-cal-2", "bg-cal-3", "bg-cal-4", "bg-cal-5"];

/** One event in "Up next" ("Up next card"): the day, the calendar's colour and name, the title, and
 * the times with where it happens ("14:00 – 15:00 · Video call"). A list item; a press opens the event. */
export function UpNextCard({ day, calendar, hue, title, when, place, open, onOpen }: {
  day: string; calendar: string; hue: number; title: string; when: string; open: boolean; onOpen: () => void;
  /** Where it happens, for the icon: a video call (a camera), a location (a map pin), or neither (a clock). */
  place?: "video" | "location";
}) {
  return (
    <li className="flex min-w-0">
      <CardButton label={`${title}, ${day}, ${when}`} pressed={open} onClick={onOpen}>
      <span className="flex min-w-0 items-center gap-2">
        <Tag tone="brand">{day}</Tag>
        <span aria-hidden="true" className={`size-2 shrink-0 rounded-pill ${DOTS[((hue % 6) + 6) % 6]}`} />
        <Text variant="small" tone="secondary" truncate>{calendar}</Text>
      </span>
      <Text variant="strong" truncate>{title}</Text>
      <span className="flex min-w-0 items-center gap-1.5">
        <Icon name={place === "video" ? "video" : place === "location" ? "map-pin" : "clock"} size={16} />
        <Text variant="small" tone="secondary" truncate>{when}</Text>
      </span>
      </CardButton>
    </li>
  );
}
