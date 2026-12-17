import type { CSSProperties } from "react";
import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

const tones = { warning: ["bg-warning-bg text-warning", "warning"], brand: ["bg-soft text-brand-text", "brand"], neutral: ["bg-subtle text-secondary", "secondary"], past: ["bg-subtle text-muted", "muted"] } as const;

// A pin's label on the Today page's day line: an icon and "15:00 · Sign-off due". Placed on the
// line by its parent (`style`), or without `style` in the flow, as in the list of pins with no
// room on the line; opens what it is about.
export function PinChip({ label, icon, tone, onClick, style }: { label: string; icon: IconName; tone: keyof typeof tones; onClick: () => void; style?: CSSProperties }) {
  const [cls, iconTone] = tones[tone];
  return (
    <button type="button" onClick={onClick} style={style} className={`${style ? "absolute" : "relative"} flex h-[26px] cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-pill px-2.5 text-label ${cls} ${FOCUS}`}>
      <Icon name={icon} size={14} tone={iconTone} />
      {label}
    </button>
  );
}
