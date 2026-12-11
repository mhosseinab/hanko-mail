import { useRef, useState, type ReactNode } from "react";
import { Avatar } from "../ui/Avatar";
import { IconButton } from "../ui/IconButton";
import { Popover } from "../ui/Popover";
import { TextButton } from "../ui/TextButton";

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
  /** Beside the name, such as Unsubscribe as a link (Gmail). */
  nameExtra?: ReactNode;
  /** Before the time, such as Summarize. */
  actions?: ReactNode;
  /** The message's headers: the detail line opens them, as Gmail's "to me" does. */
  details?: { label: string; value: string }[];
}

export function SenderLine({ initials, brand, name, detail, time, flagged, onFlag, node, timeNode, end, compact, details, nameExtra, actions }: SenderLineProps) {
  const opener = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  return (
    <div data-node={node} className={`flex ${compact ? "h-10" : "h-11"} w-full items-center gap-3`}>
      <Avatar initials={initials} brand={brand} size={36} />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex min-w-0 items-center gap-3">
          <span className="truncate text-strong text-primary">{name}</span>
          {nameExtra}
        </span>
        {details ? (
          <span ref={opener} className="flex min-w-0">
            <TextButton label={detail} iconEnd="chevron-down" onClick={() => setOpen(!open)} />
          </span>
        ) : (
          <span className="truncate text-small text-secondary">{detail}</span>
        )}
      </div>
      {actions}
      <span data-node={timeNode} className="text-small text-secondary">{time}</span>
      {onFlag && <IconButton icon="flag" label={flagged ? "Unflag" : "Flag"} pressed={flagged} onClick={onFlag} />}
      {end}
      {details && (
        <Popover anchor={opener} open={open} onClose={() => setOpen(false)} label="Message details" width={480}>
          <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 p-2">
            {details.map((d) => (
              <div key={d.label} className="contents">
                <dt className="text-right text-small text-secondary">{d.label}:</dt>
                <dd className="m-0 min-w-0 break-words text-small text-primary">{d.value}</dd>
              </div>
            ))}
          </dl>
        </Popover>
      )}
    </div>
  );
}
