import type { ReactNode } from "react";

/** A panel of the Components page that shows parts on the canvas tint (e.g. 5:207): radius 16, padding 24. Gallery only. */
export function Board({ node, width, children }: { node?: string; width: number; children: ReactNode }) {
  return (
    <div data-node={node} className="rounded-5 bg-canvas p-6" style={{ width }}>
      {children}
    </div>
  );
}
