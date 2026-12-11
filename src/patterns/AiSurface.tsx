import type { ReactNode } from "react";
import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";

/** The AI-tinted card (Figma 7:478 summary, 10:1220 rewrite, 11:1154 answer): icon, title, action, then content. */
interface AiSurfaceProps {
  icon: IconName;
  title: string;
  /** Beside the title, on the right. */
  action?: { label: string; onClick: () => void };
  /** Extra things beside the title (a tag, a count). */
  extra?: ReactNode;
  /** At the right end of the title row, in place of or before the action (a collapse chevron). */
  trailing?: ReactNode;
  /** Larger cards: "answer" (11:1154: padding 24, gap 16, at least 232 high), "rewrite" (10:1220: padding 20, gap 12). */
  roomy?: "answer" | "rewrite";
  headerNode?: string;
  radius?: 10 | 12 | 16;
  node?: string;
  children?: ReactNode;
}

const radii = { 10: "rounded-[10px]", 12: "rounded-4", 16: "rounded-5" };

export function AiSurface({ icon, title, action, extra, trailing, radius = 10, roomy, headerNode, node, children }: AiSurfaceProps) {
  return (
    <section data-node={node} aria-label={title} className={`flex w-full flex-col bg-ai ${roomy === "answer" ? "min-h-[232px] gap-4 p-6" : roomy === "rewrite" ? "gap-3 p-5" : "gap-2 p-3"} ${radii[radius]}`}>
      <div data-node={headerNode} className={`flex items-center gap-2 ${roomy ? "h-6" : "h-7"}`}>
        <Icon name={icon} size={18} tone="ai" />
        <span className="text-label text-ai-ink">{title}</span>
        {extra}
        <span className="flex-1" />
        {trailing}
        {action && (
          <Button variant="subtle" size={28} onClick={action.onClick}>
            {action.label}
          </Button>
        )}
      </div>
      {children}
    </section>
  );
}
