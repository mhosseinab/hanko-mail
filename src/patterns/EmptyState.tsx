import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";
import { Tag } from "../ui/Tag";

/** A state with nothing to show, or something to fix (Figma 16:2035 and the other cards of 16:2031). */
type EmptyStateTone = "brand" | "ai" | "warning" | "success" | "neutral";

export interface EmptyStateProps {
  tag: string;
  icon: IconName;
  title: string;
  text: string;
  /** The tint of the tag and the icon tile: accent, AI, warning, success, or subtle. */
  tone?: EmptyStateTone;
  action?: { label: string; onClick: () => void };
  node?: string;
  /** Figma nodes of the parts, for the visual checks. */
  parts?: { tag?: string; tile?: string; title?: string; text?: string; action?: string };
}

const tiles: Record<EmptyStateTone, string> = { brand: "bg-soft", ai: "bg-ai", warning: "bg-warning-bg", success: "bg-success-bg", neutral: "bg-subtle" };

export function EmptyState({ tag, icon, title, text, tone = "brand", action, node, parts = {} }: EmptyStateProps) {
  return (
    <section data-node={node} aria-label={title} className="flex size-full flex-col items-start gap-4 rounded-4 border border-border bg-surface p-6">
      <span data-node={parts.tag} className="flex">
        <Tag tone={tone}>{tag}</Tag>
      </span>
      <span data-node={parts.tile} className={`flex size-12 shrink-0 items-center justify-center rounded-4 ${tiles[tone]}`}>
        <Icon name={icon} size={24} tone={tone === "warning" ? "warning" : "brand"} />
      </span>
      <h2 data-node={parts.title} className="m-0 text-heading text-primary">{title}</h2>
      <p data-node={parts.text} className="m-0 text-ui text-secondary">{text}</p>
      {action && (
        <div className="mt-auto pt-10">
          <Button onClick={action.onClick} node={parts.action}>{action.label}</Button>
        </div>
      )}
    </section>
  );
}
