import type { ReactNode } from "react";

/** A rounded ground, radius 12. "sheet": formatted mail's grey, the same in both themes.
 * "subtle": a padded box on the theme's subtle colour (the appearance preview). */
export function Well({ tone = "sheet", height, roomy, children }: { tone?: "sheet" | "subtle" | "surface" | "ai" | /** Subtle, with less room (Ask Hanko). */ "plain"; /** A fixed height that scrolls (the AI request). */ height?: number; /** 12 between its parts instead of 8 (subtle). */ roomy?: boolean; children: ReactNode }) {
  return (
    <div style={height ? { height } : undefined} className={tone === "subtle" ? `flex w-full flex-col ${roomy ? "gap-3" : "gap-2"} rounded-4 bg-subtle p-5 ${height ? "overflow-y-auto" : ""}` : tone === "plain" ? `flex w-full flex-col items-start gap-2 rounded-4 bg-subtle p-3 ${height ? "overflow-y-auto" : ""}` : tone === "ai" ? "w-full rounded-4 bg-ai" : tone === "surface" ? "flex w-full flex-col gap-1 rounded-3 bg-surface px-4 py-[18px]" : "w-full overflow-hidden rounded-4 bg-sheet-ground"}>
      {children}
    </div>
  );
}
