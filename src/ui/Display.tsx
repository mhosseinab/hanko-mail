import type { ReactNode } from "react";

/** The welcome's large type (Figma 14:1817 44/52, 14:1818 36/44), semibold, primary. */
export function Display({ size, node, children }: { size: 44 | 36; node?: string; children: ReactNode }) {
  const cls = size === 44 ? "text-[44px] leading-[52px]" : "text-[36px] leading-[44px]";
  return (
    <p data-node={node} className={`m-0 whitespace-pre-line font-semibold text-primary ${cls}`}>
      {children}
    </p>
  );
}
