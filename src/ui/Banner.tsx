import type { ReactNode } from "react";
import { Button } from "./Button";
import { TextButton } from "./TextButton";
import { Icon, type IconName } from "./Icon";

// A notice above content ("Banner"): tint by tone, radius 12, padding 16/12, gap 12;
// the title in the tone's colour (info: primary), the text secondary, one neutral action.
type BannerTone = "warning" | "danger" | "info";
const tones: Record<BannerTone, [string, string, IconName, "warning" | "danger" | "secondary"]> = {
  warning: ["bg-warning-bg", "text-warning", "alert-triangle", "warning"],
  danger: ["bg-danger-bg", "text-danger", "alert-circle", "danger"],
  info: ["bg-subtle", "text-primary", "info-circle", "secondary"],
};

interface BannerProps {
  tone: BannerTone;
  title: string;
  text: ReactNode;
  action?: { label: string; onClick: () => void };
  /** Something after the action, such as a menu of more choices. */
  extra?: ReactNode;
  /** In place of the tone's icon (the browser sign-in's clock). */
  icon?: IconName;
  /** Padding 16 all round in place of 16/12. */
  roomy?: boolean;
  /** The action's look; neutral unless said. */
  actionVariant?: "neutral" | "subtle";
  /** One line, 44 high: the title and the action as a link (the narrow images notice). */
  line?: boolean;
}

export function Banner({ tone, title, text, action, extra, icon: ownIcon, roomy, actionVariant = "neutral", line }: BannerProps) {
  const [tint, titleTone, toneIcon, iconTone] = tones[tone];
  const icon = ownIcon ?? toneIcon;
  if (line)
    return (
      <div role={tone === "info" ? "status" : "alert"} className={`flex h-11 w-full items-center gap-3 rounded-3 px-3 ${tint}`}>
        <span className={`min-w-0 flex-1 truncate text-small ${titleTone}`}>{title}</span>
        {action && <TextButton label={action.label} link onClick={action.onClick} />}
      </div>
    );
  return (
    <div role={tone === "info" ? "status" : "alert"} className={`flex w-full flex-wrap items-center gap-3 rounded-4 px-4 ${roomy ? "py-4" : "py-3"} ${tint}`}>
      <Icon name={icon} size={20} tone={iconTone} />
      <div className="flex min-w-56 flex-1 flex-col gap-1">
        <span className={`text-strong ${titleTone}`}>{title}</span>
        <span className="text-ui text-secondary">{text}</span>
      </div>
      {action && <Button variant={actionVariant} onClick={action.onClick}>{action.label}</Button>}
      {extra}
    </div>
  );
}
