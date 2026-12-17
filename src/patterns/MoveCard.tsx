import type { ReactNode } from "react";
import { Icon } from "../ui/Icon";
import { Text } from "../ui/Text";

// "Your move" and "Their move": a knight (mirrored for theirs, so the two face each other), the
// title and a line under it, then its rows.
export function MoveCard({ title, subtitle, mirrored, children }: { title: string; subtitle: string; mirrored?: boolean; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex min-w-0 flex-1 flex-col rounded-4 border border-border bg-surface px-6 pb-2 pt-4">
      <div className="flex items-center gap-3 pb-3">
        <span className={mirrored ? "-scale-x-100" : ""}><Icon name="chess-knight" size={24} tone={mirrored ? "secondary" : "brand"} /></span>
        <div className="flex flex-col">
          <Text variant="heading" as="h2">{title}</Text>
          <Text variant="small" tone="secondary">{subtitle}</Text>
        </div>
      </div>
      <div className="flex flex-col divide-y divide-border border-t border-border">{children}</div>
    </section>
  );
}
