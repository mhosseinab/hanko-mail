import { Icon, type IconName } from "../ui/Icon";
import { TextButton } from "../ui/TextButton";

/** One line across the full width of a list, in the accent tint: an icon, the news, one action
 * on the right ("3 new senders are waiting · Review", frame 9b). 56 high, padding 16, gap 10. */
export function NoticeBar({ icon, text, action }: { icon: IconName; text: string; action: { label: string; onClick: () => void } }) {
  return (
    <div className="flex h-14 w-full shrink-0 items-center gap-2.5 bg-soft px-4">
      <Icon name={icon} size={18} tone="brand" />
      <span className="min-w-0 flex-1 truncate text-ui text-brand-text">{text}</span>
      <TextButton label={action.label} link onClick={action.onClick} />
    </div>
  );
}
