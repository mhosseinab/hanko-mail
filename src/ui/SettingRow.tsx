import type { ReactNode } from "react";

/** One setting (Figma "Setting row" 25:1973): title and description on the left, the control on the right. */
export function SettingRow({ title, description, dense, node, children }: { title: string; description?: ReactNode; /** 74 high (13:1502). */ dense?: boolean; node?: string; children?: ReactNode }) {
  return (
    <div data-node={node} className={`flex w-full items-center gap-6 ${dense ? "py-[15px]" : "py-4"}`}>
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="text-strong text-primary">{title}</span>
        {description && <span className="text-ui text-secondary">{description}</span>}
      </div>
      {children}
    </div>
  );
}
