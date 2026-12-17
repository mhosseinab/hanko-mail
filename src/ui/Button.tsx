import type { ReactNode } from "react";
import { Icon, type IconName, type IconTone } from "./Icon";

// The design's buttons: primary, neutral, the AI tint, subtle, danger.
// Padding 14/8 at 36 high, gap 8, radius 8, label text, 16 px icons.
type ButtonVariant = "primary" | "neutral" | "subtle" | "ai" | "danger";
/** 38: the tighter outlined buttons of the sender group (padding 12/8, gap 6, frame 7b). */
type ButtonSize = 28 | 32 | 36 | 38 | 40 | 44 | 48;

const variants: Record<ButtonVariant, [string, IconTone]> = {
  primary: ["bg-brand text-on-accent hover:opacity-90 active:opacity-80", "on-accent"],
  neutral: ["border border-border bg-surface text-primary hover:bg-subtle active:bg-selected", "primary"],
  subtle: ["text-secondary hover:bg-subtle active:bg-selected", "secondary"],
  ai: ["bg-ai text-ai-ink hover:opacity-90 active:opacity-80", "ai"],
  /** Outlined, in the danger colour ("Block" in the Screener). */
  danger: ["border border-border bg-surface text-danger hover:bg-danger-bg active:bg-danger-bg", "danger"],
};
const heights: Record<ButtonSize, string> = { 28: "h-7 py-1", 32: "h-8 py-1.5", 36: "h-9 py-2", 38: "h-[38px] py-2", 40: "h-10 py-2.5", 44: "h-11 py-3", 48: "h-12 py-3" };
/** The focus ring every control shares (token "focus", not in the design). Not "outline-none": the
 * unlayered rule for it in styles.css would remove the ring; the offset outranks the global :focus-visible. */
export const FOCUS = "focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-2! focus-visible:outline-focus";

interface ButtonProps {
  variant?: ButtonVariant;
  size?: ButtonSize;
  iconStart?: IconName;
  iconEnd?: IconName;
  disabled?: boolean;
  /** Fills its container's width. */
  wide?: boolean;
  /** A fixed width in px, content centred (the header's Ask Hanko is 124 wide). */
  width?: number;
  type?: "button" | "submit";
  /** An accessible name that says more than the label ("Edit event" for "Edit"); starts with the label. */
  label?: string;
  /** A choice that is on (aria-pressed). */
  pressed?: boolean;
  onClick?: () => void;
  children: ReactNode;
}

export function Button({ variant = "neutral", size = 36, iconStart, iconEnd, disabled, wide, width, type = "button", label, pressed, onClick, children }: ButtonProps) {
  const [look, tone] = variants[variant];
  const cls = [`inline-flex shrink-0 items-center justify-center ${size === 38 ? "gap-1.5 px-3" : "gap-2 px-3.5"} whitespace-nowrap rounded-3 text-label`, heights[size], look, FOCUS, wide ? "w-full" : "", disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"];
  return (
    <button type={type} aria-label={label} aria-pressed={pressed} disabled={disabled} onClick={disabled ? undefined : onClick} className={cls.filter(Boolean).join(" ")} style={width ? { width } : undefined}>
      {iconStart && <Icon name={iconStart} size={16} tone={tone} />}
      {children}
      {iconEnd && <Icon name={iconEnd} size={16} tone={tone} />}
    </button>
  );
}
