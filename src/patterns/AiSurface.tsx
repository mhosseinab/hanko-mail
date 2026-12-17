import type { ReactNode } from "react";
import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";

/** The AI-tinted card: icon, title, action, then content. */
interface AiSurfaceProps {
  icon: IconName;
  title: string;
  /** Beside the title, on the right. */
  action?: { label: string; onClick: () => void };
  /** Extra things beside the title (a tag, a count). */
  extra?: ReactNode;
  /** At the right end of the title row, in place of or before the action (a collapse chevron). */
  trailing?: ReactNode;
  /** Larger cards: "answer" (padding 24, gap 16, at least 232 high), "rewrite" (padding 20, gap 12). */
  roomy?: "answer" | "rewrite";
  radius?: 10 | 12 | 16;
  /** "done" for work the AI has finished (a translation), in the success colours. */
  tone?: "ai" | "done";
  children?: ReactNode;
}

const radii = { 10: "rounded-[10px]", 12: "rounded-4", 16: "rounded-5" };

export function AiSurface({ icon, title, action, extra, trailing, radius = 10, roomy, tone = "ai", children }: AiSurfaceProps) {
  return (
    <section aria-label={title} className={`flex w-full flex-col ${tone === "done" ? "bg-success-bg" : "bg-ai"} ${roomy === "answer" ? "min-h-[232px] gap-4 p-6" : roomy === "rewrite" ? "gap-3 p-5" : "gap-2 p-3"} ${radii[radius]}`}>
      <div className={`flex items-center gap-2 ${roomy ? "h-6" : "h-7"}`}>
        <Icon name={icon} size={18} tone={tone === "done" ? "success" : "ai"} />
        <span className={`text-label ${tone === "done" ? "text-success" : "text-ai-ink"}`}>{title}</span>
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
