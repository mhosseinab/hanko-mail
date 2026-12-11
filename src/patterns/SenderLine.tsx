import type { ReactNode } from "react";
import { Avatar } from "../ui/Avatar";
import { IconButton } from "../ui/IconButton";

/** Who wrote a message, to whom, when, and its flag (Figma 7:498). */
interface SenderLineProps {
  initials: string;
  brand?: string;
  name: string;
  /** "to me · Work" */
  detail: string;
  time: string;
  flagged?: boolean;
  onFlag?: () => void;
  node?: string;
  /** 40 high, as in the narrow frames (R08). */
  compact?: boolean;
  /** Figma id of the time, where a frame names it (41:3584). */
  timeNode?: string;
  /** In place of the flag: another action for this line (the Outbox's Edit). */
  end?: ReactNode;
}

export function SenderLine({ initials, brand, name, detail, time, flagged, onFlag, node, timeNode, end, compact }: SenderLineProps) {
  return (
    <div data-node={node} className={`flex ${compact ? "h-10" : "h-11"} w-full items-center gap-3`}>
      <Avatar initials={initials} brand={brand} size={36} />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-strong text-primary">{name}</span>
        <span className="truncate text-small text-secondary">{detail}</span>
      </div>
      <span data-node={timeNode} className="text-small text-secondary">{time}</span>
      {onFlag && <IconButton icon="flag" label={flagged ? "Unflag" : "Flag"} pressed={flagged} onClick={onFlag} />}
      {end}
    </div>
  );
}
