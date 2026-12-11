import type { ReactNode } from "react";

// A region of the window on one of the design's grounds (canvas for the header and folders,
// surface for the list and the panes), with an optional dividing line. Layout helper.
const tones = { canvas: "bg-canvas", surface: "bg-surface", subtle: "bg-subtle" };
const lines = { none: "", left: "border-l border-border", right: "border-r border-border", top: "border-t border-border", bottom: "border-b border-border" };

interface SurfaceProps {
  tone: keyof typeof tones;
  line?: keyof typeof lines;
  /** "row" lays the children out side by side; "column" one under the other. */
  direction?: "row" | "column";
  /** Scrolls its content (the panes). */
  scroll?: boolean;
  label?: string;
  /** Can take the keyboard (to scroll it with the arrow keys) without showing a ring. */
  focusable?: boolean;
  node?: string;
  children: ReactNode;
}

export function Surface({ tone, line = "none", direction = "column", scroll, label, focusable, node, children }: SurfaceProps) {
  const cls = ["flex size-full min-h-0 min-w-0", direction === "row" ? "flex-row" : "flex-col", tones[tone], lines[line], scroll ? "overflow-y-auto" : "overflow-hidden", focusable ? "outline-none" : ""];
  return (
    <section data-node={node} aria-label={label} tabIndex={focusable ? -1 : undefined} className={cls.join(" ")}>
      {children}
    </section>
  );
}
