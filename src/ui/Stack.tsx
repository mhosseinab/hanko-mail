import type { ReactNode } from "react";

// Layout helper: children in a row or a column with one of the design's gaps.
const gaps = { 0: "gap-0", 1: "gap-1", 2: "gap-2", 3: "gap-3", 4: "gap-4", 5: "gap-5", 6: "gap-6", 8: "gap-8", 10: "gap-10", 12: "gap-12" } as const;
const aligns = { start: "items-start", center: "items-center", end: "items-end", stretch: "items-stretch" } as const;
const justifies = { start: "justify-start", center: "justify-center", end: "justify-end", between: "justify-between" } as const;

interface StackProps {
  direction?: "row" | "column";
  /** In 4 px steps, as Tailwind spacing: 4 is 16 px. */
  gap?: keyof typeof gaps;
  align?: keyof typeof aligns;
  justify?: keyof typeof justifies;
  grow?: boolean;
  node?: string;
  children: ReactNode;
}

export function Stack({ direction = "column", gap = 0, align = "stretch", justify = "start", grow, node, children }: StackProps) {
  const cls = [direction === "row" ? "flex flex-row" : "flex flex-col", gaps[gap], aligns[align], justifies[justify], grow ? "min-w-0 flex-1" : ""];
  return (
    <div data-node={node} className={cls.filter(Boolean).join(" ")}>
      {children}
    </div>
  );
}
