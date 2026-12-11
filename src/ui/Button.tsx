import type { ReactNode } from "react";
import { Icon, type IconName, type IconTone } from "./Icon";

// The design's buttons (library set 5:207: 5:209 primary, 5:220 neutral, 5:232 the AI tint, 5:240 subtle).
// Padding 14/8 at 36 high, gap 8, radius 8, label text, 16 px icons.
type ButtonVariant = "primary" | "neutral" | "subtle" | "ai";
type ButtonSize = 28 | 32 | 36 | 40 | 44 | 48;

const variants: Record<ButtonVariant, [string, IconTone]> = {
  primary: ["bg-brand text-on-accent hover:opacity-90 active:opacity-80", "on-accent"],
  neutral: ["border border-border bg-surface text-primary hover:bg-subtle active:bg-selected", "primary"],
  subtle: ["text-secondary hover:bg-subtle active:bg-selected", "secondary"],
  ai: ["bg-ai text-ai-ink hover:opacity-90 active:opacity-80", "ai"],
};
const heights: Record<ButtonSize, string> = { 28: "h-7 py-1", 32: "h-8 py-1.5", 36: "h-9 py-2", 40: "h-10 py-2.5", 44: "h-11 py-3", 48: "h-12 py-3" };
/** The focus ring every control shares (token "focus", not in Figma). */
export const FOCUS = "outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus";

interface ButtonProps {
  variant?: ButtonVariant;
  size?: ButtonSize;
  iconStart?: IconName;
  iconEnd?: IconName;
  disabled?: boolean;
  /** Fills its container's width (7:1001, 15:1854). */
  wide?: boolean;
  /** A fixed width in px, content centred (the header's Ask Hanko, 7:170, is 124 wide). */
  width?: number;
  type?: "button" | "submit";
  onClick?: () => void;
  node?: string;
  children: ReactNode;
}

export function Button({ variant = "neutral", size = 36, iconStart, iconEnd, disabled, wide, width, type = "button", onClick, node, children }: ButtonProps) {
  const [look, tone] = variants[variant];
  const cls = ["inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-3 px-3.5 text-label", heights[size], look, FOCUS, wide ? "w-full" : "", disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"];
  return (
    <button data-node={node} type={type} disabled={disabled} onClick={disabled ? undefined : onClick} className={cls.filter(Boolean).join(" ")} style={width ? { width } : undefined}>
      {iconStart && <Icon name={iconStart} size={16} tone={tone} />}
      {children}
      {iconEnd && <Icon name={iconEnd} size={16} tone={tone} />}
    </button>
  );
}
