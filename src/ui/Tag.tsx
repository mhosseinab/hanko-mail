import type { ReactNode } from "react";

// A short label on a tint (Figma "Tag/<text>", e.g. 13:1457): padding 8/4, radius 6, small text.
export type TagTone = "neutral" | "brand" | "ai" | "success" | "warning" | "danger" | "surface";

const tones: Record<TagTone, string> = {
  neutral: "bg-subtle text-secondary",
  brand: "bg-soft text-brand-text",
  ai: "bg-ai text-ai-ink",
  success: "bg-success-bg text-success",
  warning: "bg-warning-bg text-warning",
  danger: "bg-danger-bg text-danger",
  surface: "bg-surface text-secondary",
};

export function Tag({ tone = "neutral", node, textNode, children }: { tone?: TagTone; node?: string; textNode?: string; children: ReactNode }) {
  return (
    <span data-node={node} className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-2 px-2 py-1 ${tones[tone]}`}>
      <span data-node={textNode} className="text-small">{children}</span>
    </span>
  );
}
