import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

/** A folder or view in the navigation ("Navigation item"): 40 high, padding 12/8, gap 12. */
interface NavItemProps {
  icon: IconName;
  label: string;
  count?: number;
  selected?: boolean;
  onClick: () => void;
}

export function NavItem({ icon, label, count, selected, onClick }: NavItemProps) {
  const tone = selected ? "text-brand-text" : "text-primary";
  return (
    <button
      type="button"
      aria-current={selected ? "page" : undefined}
      onClick={onClick}
      className={`flex h-10 w-full cursor-pointer items-center gap-3 rounded-3 px-3 text-left ${selected ? "bg-selected" : "hover:bg-subtle"} ${FOCUS}`}
    >
      <Icon name={icon} size={20} tone={selected ? "brand" : "secondary"} />
      <span className={`min-w-0 flex-1 truncate text-label ${tone}`}>{label}</span>
      {count ? <span className={`text-small ${selected ? "text-brand-text" : "text-secondary"}`}>{count.toLocaleString()}</span> : null}
    </button>
  );
}
