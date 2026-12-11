import type { ReactNode } from "react";
import { Text } from "./Text";

/** Facts side by side in one bordered row, each a small name over its value. */
export function Facts({ facts }: { facts: [string, string][] }) {
  return (
    <dl className="m-0 grid grid-cols-4 rounded-4 border border-border">
      {facts.map(([k, v]) => (
        <div key={k} className="flex min-w-0 flex-col gap-1 border-r border-border px-4 py-3 last:border-r-0">
          <dt><Text variant="small" tone="secondary">{k}</Text></dt>
          <dd className="m-0"><Text truncate>{v}</Text></dd>
        </div>
      ))}
    </dl>
  );
}

/** A bordered box with a bar on top (a title and an action) over its content, padded 16. */
export function Panel({ bar, children }: { bar: ReactNode; children: ReactNode }) {
  return (
    <div className="rounded-4 border border-border">
      <div className="flex items-center justify-between border-b border-border py-2 pl-4 pr-2">{bar}</div>
      <div className="p-4">{children}</div>
    </div>
  );
}
