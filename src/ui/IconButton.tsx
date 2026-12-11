import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";
import { Tooltip } from "./Tooltip";

// An icon alone (Figma "Action/<icon>" frames, e.g. 7:429): radius 8, the icon centred.
const sizes = { 24: ["size-6", 16], 28: ["size-7", 18], 32: ["size-8", 18], 44: ["size-11", 18] } as const;

interface IconButtonProps {
  icon: IconName;
  /** The accessible name, also shown as a tooltip. */
  label: string;
  size?: keyof typeof sizes;
  /** A toggle that is on (aria-pressed). */
  pressed?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  node?: string;
}

export function IconButton({ icon, label, size = 32, pressed, disabled, onClick, node }: IconButtonProps) {
  const [box, iconSize] = sizes[size];
  const cls = ["inline-flex shrink-0 items-center justify-center rounded-3", box, FOCUS, pressed ? "bg-selected" : "hover:bg-subtle active:bg-selected", disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"];
  return (
    <Tooltip text={label}>
    <button data-node={node} type="button" aria-label={label} aria-pressed={pressed} disabled={disabled} onClick={disabled ? undefined : onClick} className={cls.join(" ")}>
      <Icon name={icon} size={iconSize} tone={pressed ? "brand" : "secondary"} />
    </button>
    </Tooltip>
  );
}
