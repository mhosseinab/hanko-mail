import type { ReactNode } from "react";

/** The welcome's large type (44/52 and 36/44), semibold, primary. */
export function Display({ size, children }: { size: 44 | 36; children: ReactNode }) {
  const cls = size === 44 ? "text-[44px] leading-[52px]" : "text-[36px] leading-[44px]";
  return (
    <p className={`m-0 whitespace-pre-line font-semibold text-primary ${cls}`}>
      {children}
    </p>
  );
}
