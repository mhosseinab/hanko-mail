import type { ReactNode } from "react";
import { Icon } from "../ui/Icon";
import { Text } from "../ui/Text";
import { TextButton } from "../ui/TextButton";

// "The quiet pile": a card with a stack of layers, its title and line, the pile tiles, and a link
// to the Other tab at the far end.
export function QuietPile({ onOpenOther, children }: { onOpenOther: () => void; children: ReactNode }) {
  return (
    <section aria-label="The quiet pile" className="flex flex-wrap items-center gap-4 rounded-4 border border-border bg-surface px-6 py-5">
      <div className="flex w-[260px] items-start gap-2.5 self-start">
        <Icon name="stack-3" size={24} tone="secondary" />
        <div className="flex flex-col">
          <Text variant="heading" as="h2">The quiet pile</Text>
          <Text variant="small" tone="secondary">Nothing here needs you today.</Text>
        </div>
      </div>
      <div className="flex flex-1 flex-wrap items-center gap-4 pt-3">{children}</div>
      <div className="pt-3"><TextButton link label="Open Other" onClick={onOpenOther} /></div>
    </section>
  );
}
