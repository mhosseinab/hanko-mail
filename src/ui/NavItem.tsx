import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

/** A folder or view in the navigation ("Navigation item"): 40 high, padding 12/8, gap 12. */
interface NavItemProps {
  icon: IconName;
  label: string;
  count?: number;
  selected?: boolean;
  /** A view under another one (Newsletters under All inboxes, frame 7): 36 high, an 18 px icon,
   * regular text that is semibold when selected. */
  sub?: boolean;
  onClick: () => void;
}

export function NavItem({ icon, label, count, selected, sub, onClick }: NavItemProps) {
  const tone = selected ? "text-brand-text" : "text-primary";
  const text = sub ? (selected ? "text-strong" : "text-ui") : "text-label";
  return (
    <button
      type="button"
      aria-current={selected ? "page" : undefined}
      onClick={onClick}
      className={`flex ${sub ? "h-9 gap-2.5" : "h-10 gap-3"} w-full cursor-pointer items-center rounded-3 px-3 text-left ${selected ? "bg-selected" : "hover:bg-subtle"} ${FOCUS}`}
    >
      <Icon name={icon} size={sub ? 18 : 20} tone={selected ? "brand" : "secondary"} />
      <span className={`min-w-0 flex-1 truncate ${text} ${tone}`}>{label}</span>
      {count ? <span className={`text-small ${selected ? "text-brand-text" : "text-secondary"}`}>{count.toLocaleString()}</span> : null}
    </button>
  );
}
