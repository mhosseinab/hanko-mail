import { Icon, type IconName } from "./Icon";

const tones = { warning: ["bg-warning-bg text-warning", "warning"], brand: ["bg-soft text-brand-text", "brand"], neutral: ["bg-subtle text-secondary", "secondary"] } as const;

// A rounded count with its icon: the Today page's "2 due", "3 your move".
export function CountPill({ icon, label, tone, onClick }: { icon: IconName; label: string; tone: keyof typeof tones; onClick?: () => void }) {
  const [cls, iconTone] = tones[tone];
  return (
    <button type="button" onClick={onClick} className={`cursor-pointer flex h-7 items-center gap-1.5 rounded-pill pl-2 pr-2.5 text-label ${cls}`}>
      <Icon name={icon} size={14} tone={iconTone} />
      {label}
    </button>
  );
}
