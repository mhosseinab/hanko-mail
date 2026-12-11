import type { ReactNode } from "react";

/** A row of controls on a rounded ground: the formatting bar (subtle, 40 high) and the AI line's
 * back and forward steps (ai, 48 high). */
export function Pill({ tone, tall, role, label, children }: { tone: "subtle" | "ai"; tall?: boolean; role?: "toolbar"; label?: string; children: ReactNode }) {
  const cls = tone === "ai" ? "bg-ai" : "bg-subtle";
  return (
    <div role={role} aria-label={label} className={`flex w-fit items-center gap-0.5 px-2 ${tall ? "h-12 rounded-[24px]" : "h-10 rounded-[20px]"} ${cls}`}>
      {children}
    </div>
  );
}
