import type { ReactNode } from "react";

/** A rounded ground, radius 12. "sheet": formatted mail's grey, the same in both themes (41:3949).
 * "subtle": a padded box on the theme's subtle colour (the appearance preview, 28:2822). */
export function Well({ tone = "sheet", node, height, roomy, children }: { tone?: "sheet" | "subtle" | "surface" | "ai"; node?: string; /** A fixed height that scrolls (the AI request, 14:1912). */ height?: number; /** 12 between its parts instead of 8 (subtle). */ roomy?: boolean; children: ReactNode }) {
  return (
    <div data-node={node} style={height ? { height } : undefined} className={tone === "subtle" ? `flex w-full flex-col ${roomy ? "gap-3" : "gap-2"} rounded-4 bg-subtle p-5 ${height ? "overflow-y-auto" : ""}` : tone === "ai" ? "w-full rounded-4 bg-ai" : tone === "surface" ? "flex w-full flex-col gap-1 rounded-3 bg-surface px-4 py-[18px]" : "w-full overflow-hidden rounded-4 bg-sheet-ground"}>
      {children}
    </div>
  );
}
