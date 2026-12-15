import { FOCUS } from "./Button";

/** Initials in a round tint, or a sender's logo ("Avatar"). */
interface AvatarProps {
  initials: string;
  size?: 24 | 32 | 36;
  /** A logo image URL for a well-known sender, shown instead of the initials. */
  brand?: string;
  /** "soft" is the account colour of the folder navigation. */
  tone?: "avatar" | "soft";
  /** A calendar colour (0–5) filled behind white initials instead (the event's people, frame 36). */
  hue?: number;
  /** Makes it a button (the account menu); `label` names it. */
  onClick?: () => void;
  label?: string;
}

const sizes = { 24: "size-6", 32: "size-8", 36: "size-9" };
const HUES = ["bg-cal-0", "bg-cal-1", "bg-cal-2", "bg-cal-3", "bg-cal-4", "bg-cal-5"];

export function Avatar({ initials, size = 32, brand, tone = "avatar", hue, onClick, label }: AvatarProps) {
  const Tag = onClick ? "button" : "span";
  return (
    <Tag type={onClick ? "button" : undefined} onClick={onClick} aria-label={onClick ? label : undefined} className={`inline-flex ${onClick ? `cursor-pointer ${FOCUS}` : ""} ${sizes[size]} shrink-0 items-center justify-center overflow-hidden rounded-pill ${hue !== undefined ? HUES[((hue % 6) + 6) % 6] : tone === "soft" ? "bg-soft" : "bg-avatar"}`} aria-hidden={onClick ? undefined : true}>
      {brand ? <img src={brand} alt="" className="size-full object-cover" /> : <span className={`text-small ${hue !== undefined ? "font-medium text-on-accent" : "text-brand-text"}`}>{initials}</span>}
    </Tag>
  );
}
