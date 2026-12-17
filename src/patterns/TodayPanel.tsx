import type { ReactNode } from "react";
import { Text } from "../ui/Text";

export function TodayPanel({ title, subtitle, action, children, compact }: {
  title: string; subtitle?: string; action?: ReactNode; children?: ReactNode; compact?: boolean;
}) {
  return <section className="flex min-w-0 flex-col gap-3 rounded-4 border border-border bg-surface px-5 py-4">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <div>
        <Text as="h2" variant={compact ? "label" : "heading"} tone={compact ? "brand" : "primary"}>{title}</Text>
        {subtitle && <Text variant="small" tone="secondary">{subtitle}</Text>}
      </div>
      {action}
    </div>
    {children}
  </section>;
}
