import type { ReactNode } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A small button showing text or a glyph, 32 high: the formatting bar's drop-downs (`chevron`),
 * the composer's "Aa" toggle (`pressed`), an emoji in the picker (`glyph`: 36 square, 22 px). */
export function ToolButton({ label, pressed, chevron, glyph, onClick, children }: { label: string; pressed?: boolean; chevron?: boolean; glyph?: boolean; onClick: () => void; children: ReactNode }) {
  const shape = glyph ? "size-9 justify-center text-[22px]" : chevron ? "h-8 gap-1 px-2 text-left text-ui" : "size-8 justify-center text-label";
  const tone = pressed ? "bg-selected text-brand-text" : "text-secondary hover:bg-subtle";
  return (
    <button type="button" aria-label={label} title={label} aria-pressed={pressed} onClick={onClick} className={`inline-flex shrink-0 cursor-pointer items-center rounded-3 ${shape} ${tone} ${FOCUS}`}>
      {children}
      {chevron && <Icon name="chevron-down" size={14} />}
    </button>
  );
}
