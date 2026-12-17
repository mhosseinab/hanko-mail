import {
  IconAlertCircle, IconAlertTriangle, IconArchive, IconArrowDown, IconArrowLeft, IconArrowsSort, IconRefresh, IconArrowsMaximize, IconBell, IconCheck, IconChevronDown, IconChevronLeft, IconChevronRight, IconClock, IconCopy,
  IconDatabase, IconDots, IconFilter, IconFlag, IconFolder, IconInbox, IconInfoCircle, IconMail, IconMenu2, IconPalette, IconPaperclip, IconPencil,
  IconPlus, IconSearch, IconSend, IconSettings, IconShieldCheck, IconSparkles, IconStar, IconTrash, IconWand, IconWifiOff, IconX,
  IconAlignLeft, IconArrowBackUp, IconArrowForwardUp, IconBold, IconClearFormatting, IconDotsVertical, IconIndentDecrease, IconIndentIncrease,
  IconItalic, IconLink, IconList, IconListNumbers, IconMoodSmile, IconPhoto, IconQuote, IconSignature, IconTextColor, IconTextSize, IconUnderline,
  IconMapPin, IconVideo, IconWorld, IconRepeat, IconUsers, IconLock, IconArrowRight, IconUserStar, IconBox, IconTemplate, IconBellRinging, IconMailQuestion, IconHourglass, IconCalendarDue, IconCalendar, IconNews, IconReceipt, IconStack2, IconDoorEnter, IconUserCheck, IconBan, IconSun, IconSunrise, IconMoon, IconChessKnight, IconStack3, IconMessageReply, IconWriting, IconWebhook, IconForms, IconEyeOff,
} from "@tabler/icons-react";

// The 64 icons of the design ("Icon/<name>"). The only importer of Tabler.
const icons = {
  inbox: IconInbox, search: IconSearch, archive: IconArchive, trash: IconTrash, pencil: IconPencil, "chevron-down": IconChevronDown,
  "chevron-left": IconChevronLeft, "chevron-right": IconChevronRight, star: IconStar, clock: IconClock, send: IconSend, folder: IconFolder,
  dots: IconDots, paperclip: IconPaperclip, settings: IconSettings, x: IconX, plus: IconPlus, check: IconCheck, wand: IconWand,
  sparkles: IconSparkles, "shield-check": IconShieldCheck, "arrows-maximize": IconArrowsMaximize, "arrow-left": IconArrowLeft, copy: IconCopy,
  mail: IconMail, bell: IconBell, palette: IconPalette, filter: IconFilter, database: IconDatabase, "info-circle": IconInfoCircle,
  "wifi-off": IconWifiOff, menu: IconMenu2, flag: IconFlag, "alert-circle": IconAlertCircle, "alert-triangle": IconAlertTriangle,
  link: IconLink, "mood-smile": IconMoodSmile, photo: IconPhoto, signature: IconSignature, "dots-vertical": IconDotsVertical, bold: IconBold,
  italic: IconItalic, underline: IconUnderline, "text-size": IconTextSize, list: IconList, "list-numbers": IconListNumbers, "align-left": IconAlignLeft,
  "indent-increase": IconIndentIncrease, "indent-decrease": IconIndentDecrease, quote: IconQuote, "clear-formatting": IconClearFormatting,
  "arrow-back-up": IconArrowBackUp, "arrow-down": IconArrowDown, "arrows-sort": IconArrowsSort, refresh: IconRefresh, "arrow-forward-up": IconArrowForwardUp, "text-color": IconTextColor,
  video: IconVideo, "map-pin": IconMapPin, world: IconWorld, repeat: IconRepeat, users: IconUsers, lock: IconLock, "arrow-right": IconArrowRight, "user-star": IconUserStar, box: IconBox, template: IconTemplate, "bell-ringing": IconBellRinging, "mail-question": IconMailQuestion, hourglass: IconHourglass, "calendar-due": IconCalendarDue, calendar: IconCalendar, news: IconNews, receipt: IconReceipt, "stack-2": IconStack2, "door-enter": IconDoorEnter, "user-check": IconUserCheck, ban: IconBan, sun: IconSun, sunrise: IconSunrise, moon: IconMoon, "chess-knight": IconChessKnight, "stack-3": IconStack3, "message-reply": IconMessageReply, writing: IconWriting, webhook: IconWebhook, forms: IconForms, "eye-off": IconEyeOff, IconForms,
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
  size?: 12 | 14 | 16 | 18 | 20 | 24;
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
