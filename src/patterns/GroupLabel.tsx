import { Icon, type IconName } from "../ui/Icon";
import { IconButton } from "../ui/IconButton";
import { TextButton } from "../ui/TextButton";

/** A 28-high row naming a group of a list: "Today", "Pinned", "Newsletters"; with an icon, a count
 * after the label, and one accent action on the right when given ("Mark all read", frames 3a, 7b). */
interface GroupLabelProps {
  label: string;
  icon?: IconName;
  /** How many items the group holds, after the label in muted text. */
  count?: number;
  /** Muted words after the label: "9 · 3 unread", "1 person". */
  note?: string;
  action?: { label: string; onClick: () => void };
  /** 32 high, as the Other tab and Screener headings (frames 7b, 9a). */
  tall?: boolean;
  /** A chevron before the label that closes the group to this heading, or opens it again. */
  fold?: { open: boolean; onToggle: () => void };
}

export function GroupLabel({ label, icon, count, note, action, tall, fold }: GroupLabelProps) {
  return (
    <div role="presentation" className={`flex ${tall ? "h-8" : "h-7"} w-full items-center gap-1.5 bg-subtle px-4`}>
      {fold && <IconButton icon={fold.open ? "chevron-down" : "chevron-right"} size={20} label={`${fold.open ? "Close" : "Open"} ${label}`} onClick={fold.onToggle} />}
      {icon && <Icon name={icon} size={14} />}
      <span className="flex min-w-0 flex-1 items-center gap-1.5">
        <span className="min-w-0 truncate text-small text-secondary">{label}</span>
        {note && <>{" "}<span className="shrink-0 text-small text-muted">· {note}</span></>}
        {count !== undefined && <span className="shrink-0 text-small text-muted">{count}</span>}
      </span>
      {action && <TextButton label={action.label} accent onClick={action.onClick} />}
    </div>
  );
}
