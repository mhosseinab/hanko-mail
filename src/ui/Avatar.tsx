import { FOCUS } from "./Button";

/** Initials in a round tint, or a sender's logo (Figma "Avatar", 5:129). */
interface AvatarProps {
  initials: string;
  size?: 24 | 32 | 36;
  /** A logo image URL for a well-known sender, shown instead of the initials. */
  brand?: string;
  /** "soft" is the account colour of the folder navigation (7:279). */
  tone?: "avatar" | "soft";
  node?: string;
  textNode?: string;
  /** Makes it a button (the account menu, 7:183); `label` names it. */
  onClick?: () => void;
  label?: string;
}

const sizes = { 24: "size-6", 32: "size-8", 36: "size-9" };

export function Avatar({ initials, size = 32, brand, tone = "avatar", node, textNode, onClick, label }: AvatarProps) {
  const Tag = onClick ? "button" : "span";
  return (
    <Tag data-node={node} type={onClick ? "button" : undefined} onClick={onClick} aria-label={onClick ? label : undefined} className={`inline-flex ${onClick ? `cursor-pointer ${FOCUS}` : ""} ${sizes[size]} shrink-0 items-center justify-center overflow-hidden rounded-pill ${tone === "soft" ? "bg-soft" : "bg-avatar"}`} aria-hidden={onClick ? undefined : true}>
      {brand ? <img src={brand} alt="" className="size-full object-cover" /> : <span data-node={textNode} className="text-small text-brand-text">{initials}</span>}
    </Tag>
  );
}
