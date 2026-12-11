import type { ReactNode } from "react";
import { IconButton } from "../ui/IconButton";

/** Icon buttons on the left, position and paging on the right (Figma 7:428): 52 high, padding 24, gap 8. */
interface PaneToolbarProps {
  /** The action buttons, left to right. */
  children: ReactNode;
  /** "1 of 24" */
  position?: string;
  onPrevious?: () => void;
  onNext?: () => void;
  node?: string;
  parts?: { position?: string; previous?: string; next?: string };
  /** The narrow window's toolbar (R02, 15:1819): back first, the actions at the end; 56 high, targets 44. */
  onBack?: () => void;
}

export function PaneToolbar({ children, position, onPrevious, onNext, node, parts = {}, onBack }: PaneToolbarProps) {
  if (onBack)
    return (
      <div data-node={node} role="toolbar" className="flex h-14 w-full shrink-0 items-center gap-1 bg-surface px-2 py-1.5">
        <IconButton icon="arrow-left" size={44} label="Back" onClick={onBack} />
        <span className="flex-1" />
        {children}
      </div>
    );
  return (
    <div data-node={node} role="toolbar" className="flex h-[52px] w-full items-center gap-2 bg-surface px-6">
      {children}
      <span className="flex-1" />
      {position && <span data-node={parts.position} className="text-small text-secondary">{position}</span>}
      {onPrevious && <IconButton icon="chevron-left" label="Previous message" onClick={onPrevious} node={parts.previous} />}
      {onNext && <IconButton icon="chevron-right" label="Next message" onClick={onNext} node={parts.next} />}
    </div>
  );
}
