import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";
import { Tag } from "../ui/Tag";

/** A state with nothing to show, or something to fix. */
type EmptyStateTone = "brand" | "ai" | "warning" | "success" | "neutral";

export interface EmptyStateProps {
  tag: string;
  icon: IconName;
  title: string;
  text: string;
  /** The tint of the tag and the icon tile: accent, AI, warning, success, or subtle. */
  tone?: EmptyStateTone;
  action?: { label: string; onClick: () => void };
}

const tiles: Record<EmptyStateTone, string> = { brand: "bg-soft", ai: "bg-ai", warning: "bg-warning-bg", success: "bg-success-bg", neutral: "bg-subtle" };

export function EmptyState({ tag, icon, title, text, tone = "brand", action }: EmptyStateProps) {
  return (
    <section aria-label={title} className="flex size-full flex-col items-start gap-4 rounded-4 border border-border bg-surface p-6">
      <span className="flex">
        <Tag tone={tone}>{tag}</Tag>
      </span>
      <span className={`flex size-12 shrink-0 items-center justify-center rounded-4 ${tiles[tone]}`}>
        <Icon name={icon} size={24} tone={tone === "warning" ? "warning" : "brand"} />
      </span>
      <h2 className="m-0 text-heading text-primary">{title}</h2>
      <p className="m-0 text-ui text-secondary">{text}</p>
      {action && (
        <div className="mt-auto pt-10">
          <Button onClick={action.onClick}>{action.label}</Button>
        </div>
      )}
    </section>
  );
}
