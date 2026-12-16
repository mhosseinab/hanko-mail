import { Icon, type IconName } from "../ui/Icon";
import { TextButton } from "../ui/TextButton";

/** A 28-high row naming a group of a list: "Today", "Pinned", "Newsletters"; with an icon and one
 * action on the right when given ("Mark all read"). */
export function GroupLabel({ label, icon, action }: { label: string; icon?: IconName; action?: { label: string; onClick: () => void } }) {
  return (
    <div role="presentation" className="flex h-7 w-full items-center gap-2 bg-subtle px-4">
      {icon && <Icon name={icon} size={14} />}
      <span className="min-w-0 flex-1 truncate text-small text-secondary">{label}</span>
      {action && <TextButton label={action.label} onClick={action.onClick} />}
    </div>
  );
}
