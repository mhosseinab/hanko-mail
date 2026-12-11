import { Children, type ReactNode } from "react";

/** Fields side by side, 16 apart, sharing the width; `widths` fixes some (a port is 96). */
export function FormRow({ widths, children }: { widths?: (number | undefined)[]; children: ReactNode }) {
  return (
    <div className="flex w-full gap-4">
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
