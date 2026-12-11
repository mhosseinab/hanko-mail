import { Children, type ReactNode } from "react";

/** Fields side by side, 16 apart (Figma 26:2174), sharing the width; `widths` fixes some (a port is 96). */
export function FormRow({ node, widths, children }: { node?: string; widths?: (number | undefined)[]; children: ReactNode }) {
  return (
    <div data-node={node} className="flex w-full gap-4">
      {Children.toArray(children).map((c, i) => {
        const w = widths?.[i];
        return (
          <div key={i} className={w ? "shrink-0" : "min-w-0 flex-1"} style={w ? { width: w } : undefined}>
            {c}
          </div>
        );
      })}
    </div>
  );
}
