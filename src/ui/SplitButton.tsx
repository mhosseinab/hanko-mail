import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

/** The primary action with a menu of alternatives beside it (Figma "Send split button", 49:4349). */
interface SplitButtonProps {
  label: string;
  icon?: IconName;
  onClick: () => void;
  /** Opens the menu of alternatives ("Send later"). */
  onMenu: () => void;
  menuLabel: string;
  disabled?: boolean;
  node?: string;
  parts?: { main?: string; menu?: string };
}

export function SplitButton({ label, icon, onClick, onMenu, menuLabel, disabled, node, parts = {} }: SplitButtonProps) {
  const part = `inline-flex h-10 items-center bg-brand text-label text-on-accent hover:opacity-90 active:opacity-80 ${FOCUS} ${disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"}`;
  return (
    <span data-node={node} className="inline-flex shrink-0 gap-px">
      <button type="button" data-node={parts.main} disabled={disabled} onClick={onClick} className={`${part} gap-2 rounded-l-3 px-5`}>
        {icon && <Icon name={icon} size={16} tone="on-accent" />}
        {label}
      </button>
      <button type="button" data-node={parts.menu} aria-label={menuLabel} title={menuLabel} aria-haspopup="menu" disabled={disabled} onClick={onMenu} className={`${part} w-8 justify-center rounded-r-3`}>
        <Icon name="chevron-down" size={18} tone="on-accent" />
      </button>
    </span>
  );
}
