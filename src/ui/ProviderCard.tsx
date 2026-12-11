import type { ReactNode } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** The AI connection (Figma 13:1497): the chosen one AI-tinted with the brand border and a check. */
export function ProviderCard({ title, text, selected, onClick, link, node }: { title: string; text: string; selected: boolean; onClick: () => void; link?: ReactNode; node?: string }) {
  return (
    <div data-node={node} className={`relative flex h-[116px] w-full flex-col gap-2 rounded-4 border px-5 py-6 ${selected ? "border-brand bg-ai" : "border-border bg-surface"}`}>
      <button type="button" aria-pressed={selected} onClick={onClick} className={`absolute inset-0 cursor-pointer rounded-4 ${FOCUS}`} aria-label={title} />
      <span className="pointer-events-none flex h-5 items-center gap-2">
        <span className="flex-1 text-strong text-primary">{title}</span>
        {selected && <Icon name="check" size={18} tone="brand" />}
      </span>
      <span className="pointer-events-none text-ui text-secondary">{text}</span>
      {link && <span className="relative">{link}</span>}
    </div>
  );
}
