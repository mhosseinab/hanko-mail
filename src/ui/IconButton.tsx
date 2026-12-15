import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";
import { Tooltip } from "./Tooltip";

// An icon alone ("Action/<icon>" frames): radius 8, the icon centred.
const sizes = { 20: ["size-5 rounded-2", 14], 24: ["size-6 rounded-3", 16], 28: ["size-7 rounded-3", 18], 32: ["size-8 rounded-3", 18], 44: ["size-11 rounded-3", 18] } as const;

interface IconButtonProps {
  icon: IconName;
  /** The accessible name, also shown as a tooltip. */
  label: string;
  size?: keyof typeof sizes;
  /** A toggle that is on (aria-pressed). */
  pressed?: boolean;
  /** A menu it opens is open: the grey of a pressed key, no colour. */
  open?: boolean;
  /** Marks a setting that is not the default (Filter on Unread): blue, with a dot. */
  marked?: boolean;
  /** Drawn with a border, on the surface (the event summary's tools, frame 36a). */
  outlined?: boolean;
  /** On the border's grey, without one (the Calendar tab's +, frame 38d). */
  filled?: boolean;
  disabled?: boolean;
  onClick?: () => void;
}

export function IconButton({ icon, label, size = 32, pressed, open, marked, outlined, filled, disabled, onClick }: IconButtonProps) {
  const [box, iconSize] = sizes[size];
  const cls = ["relative inline-flex shrink-0 items-center justify-center", box, FOCUS, outlined ? "border border-border bg-surface" : "", pressed ? "bg-selected" : open ? "bg-subtle" : filled ? "bg-border hover:bg-selected" : "hover:bg-subtle active:bg-selected", disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"];
  return (
    <Tooltip text={label}>
    <button type="button" aria-label={label} aria-pressed={pressed} aria-expanded={open} disabled={disabled} onClick={disabled ? undefined : onClick} className={cls.join(" ")}>
      <Icon name={icon} size={iconSize} tone={pressed || marked ? "brand" : "secondary"} />
      {marked && <span className="absolute right-1 top-1 size-1.5 rounded-pill bg-brand" />}
    </button>
    </Tooltip>
  );
}
