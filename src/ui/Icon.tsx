import {
  IconAlertCircle, IconAlertTriangle, IconArchive, IconArrowLeft, IconArrowsMaximize, IconBell, IconCheck, IconChevronDown, IconChevronLeft, IconChevronRight, IconClock, IconCopy,
  IconDatabase, IconDots, IconFilter, IconFlag, IconFolder, IconInbox, IconInfoCircle, IconMail, IconMenu2, IconPalette, IconPaperclip, IconPencil,
  IconPlus, IconSearch, IconSend, IconSettings, IconShieldCheck, IconSparkles, IconStar, IconTrash, IconWand, IconWifiOff, IconX,
} from "@tabler/icons-react";

// The 35 icons of the design ("Icon/<name>"). The only importer of Tabler.
const icons = {
  inbox: IconInbox, search: IconSearch, archive: IconArchive, trash: IconTrash, pencil: IconPencil, "chevron-down": IconChevronDown,
  "chevron-left": IconChevronLeft, "chevron-right": IconChevronRight, star: IconStar, clock: IconClock, send: IconSend, folder: IconFolder,
  dots: IconDots, paperclip: IconPaperclip, settings: IconSettings, x: IconX, plus: IconPlus, check: IconCheck, wand: IconWand,
  sparkles: IconSparkles, "shield-check": IconShieldCheck, "arrows-maximize": IconArrowsMaximize, "arrow-left": IconArrowLeft, copy: IconCopy,
  mail: IconMail, bell: IconBell, palette: IconPalette, filter: IconFilter, database: IconDatabase, "info-circle": IconInfoCircle,
  "wifi-off": IconWifiOff, menu: IconMenu2, flag: IconFlag, "alert-circle": IconAlertCircle, "alert-triangle": IconAlertTriangle,
} as const;

export type IconName = keyof typeof icons;
export const ICON_NAMES = Object.keys(icons) as IconName[];
export type IconTone = "secondary" | "primary" | "muted" | "brand" | "ai" | "on-accent" | "danger" | "warning" | "success" | "inherit";

const tones: Record<IconTone, string> = {
  secondary: "text-secondary", primary: "text-primary", muted: "text-muted", brand: "text-brand-text", ai: "text-ai-ink",
  "on-accent": "text-on-accent", danger: "text-danger", warning: "text-warning", success: "text-success", inherit: "",
};

interface IconProps {
  name: IconName;
  size?: 14 | 16 | 18 | 20 | 24;
  tone?: IconTone;
}

/** A design icon. Decorative: the control around it carries the name. Stroke 1.6 at 20 px, as drawn. */
export function Icon({ name, size = 20, tone = "secondary" }: IconProps) {
  const Tabler = icons[name];
  return (
    <span data-icon={name} className={`inline-flex shrink-0 ${tones[tone]}`} aria-hidden="true">
      <Tabler size={size} stroke={1.6 * (24 / 20)} />
    </span>
  );
}
