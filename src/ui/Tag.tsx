import type { ReactNode } from "react";
import { Spinner } from "./Spinner";

// A short label on a tint ("Tag/<text>"): padding 8/4, radius 6, small text.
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

export function Tag({ tone = "neutral", busy, pill, children }: { tone?: TagTone; /** Something is under way. */ busy?: boolean; /** Round and in caption text ("Day tag", frame 38a). */ pill?: boolean; children: ReactNode }) {
  return (
    <span className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap ${pill ? "rounded-pill px-2 py-0.5" : "rounded-2 px-2 py-1"} ${tones[tone]}`}>
      {busy && <Spinner />}
      <span className={pill ? "text-caption" : "text-small"}>{children}</span>
    </span>
  );
}
