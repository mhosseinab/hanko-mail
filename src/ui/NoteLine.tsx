import type { ReactNode } from "react";
import { Icon, type IconName } from "./Icon";

/** A quiet one-line note on the subtle ground (Figma "AI choice", 14:1875): icon, text; radius 10, padding 16. */
export function NoteLine({ icon = "shield-check", node, children }: { icon?: IconName; node?: string; children: ReactNode }) {
  return (
    <div data-node={node} className="flex w-full items-center gap-3 rounded-[10px] bg-subtle p-4">
      <Icon name={icon} size={20} tone="success" />
      <span className="text-ui text-secondary">{children}</span>
    </div>
  );
}
