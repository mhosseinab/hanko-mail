import type { ReactNode } from "react";
import { Icon, type IconName } from "./Icon";

/** A quiet one-line note on the subtle ground ("AI choice"): icon, text; radius 10, padding 16. */
export function NoteLine({ icon = "shield-check", children }: { icon?: IconName; children: ReactNode }) {
  return (
    <div className="flex w-full items-center gap-3 rounded-[10px] bg-subtle p-4">
      <Icon name={icon} size={20} tone="success" />
      <span className="text-ui text-secondary">{children}</span>
    </div>
  );
}
