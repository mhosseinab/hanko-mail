import type { MouseEvent } from "react";
import { Avatar } from "./Avatar";
import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";
import { IconButton } from "./IconButton";
import { IconText } from "./IconText";

// A message in a list ("Mail row": Read, Unread, Selected with a 3 px brand edge,
// Hover with quick actions). One component at 340, 300, 390 and 1148 wide.
export type Density = "roomy" | "cozy" | "compact";
const pad: Record<Density, string> = { roomy: "py-5", cozy: "py-[15px]", compact: "py-2" };
/** Row heights by density: the list lays rows out by these. */
export const ROW_HEIGHT: Record<Density, number> = { roomy: 102, cozy: 92, compact: 58 };

interface MailRowProps {
  sender: string;
  initials: string;
  /** A sender's logo, when known. */
  brand?: string;
  time: string;
  subject: string;
  snippet: string;
  /** The attached file it was found in, instead of the snippet. */
  file?: string;
  threadCount?: number;
  attachment?: boolean;
  flagged?: boolean;
  /** From a priority sender: the user-star mark before the name. */
  priority?: boolean;
  /** Several messages from this sender folded into this row: how many more, and whether they are shown. */
  group?: { more: number; open: boolean };
  /** An icon in place of the time, named for assistive tech (the box of a set-aside message, frame 3a). */
  timeIcon?: { icon: IconName; label: string };
  /** A deadline: a chip in place of the time (warning, or danger once overdue). */
  due?: { label: string; tone: "warning" | "danger" };
  state: "read" | "unread";
  selected?: boolean;
  /** Ticked for a bulk action: the avatar becomes a check. */
  checked?: boolean;
  /** Draw the hover state without the pointer (the gallery). */
  hover?: boolean;
  density?: Density;
  onClick: (e: MouseEvent) => void;
  /** Clicking the avatar circle ticks the message for a bulk action. */
  onCheck?: () => void;
  /** Archive, Delete, Snooze, Flag on hover; left out where the list has no such actions. */
  quick?: { archive: () => void; remove: () => void; snooze: () => void; flag: () => void };
}

export function MailRow(p: MailRowProps) {
  const strong = p.state === "unread" || p.selected;
  const text = strong ? "text-strong" : "text-ui";
  const back = p.selected ? "bg-selected border-l-[3px] border-brand pl-[13px]" : p.checked ? "bg-selected pl-4" : p.selected ? "bg-selected border-l-[3px] border-brand pl-[13px]" : p.hover ? "bg-subtle pl-4" : "bg-surface hover:bg-subtle pl-4";
  const indicators: IconName[] = [...(p.attachment ? ["paperclip" as const] : []), ...(p.flagged ? ["flag" as const] : [])];
  const circle = p.checked ? (
    <span className="inline-flex size-8 shrink-0 items-center justify-center rounded-pill bg-brand" aria-label="Selected">
      <Icon name="check" size={16} tone="on-accent" />
    </span>
  ) : (
    <Avatar initials={p.initials} brand={p.brand} />
  );
  return (
    <div className={`group relative flex w-full items-center gap-3 pr-4 ${pad[p.density ?? "cozy"]} ${back}`}>
      {p.onCheck ? (
        <button type="button" onClick={p.onCheck} aria-pressed={!!p.checked} aria-label={p.checked ? "Deselect" : "Select"} className={`relative z-10 shrink-0 cursor-pointer rounded-pill ${FOCUS}`}>
          {circle}
        </button>
      ) : (
        circle
      )}
      <button type="button" onClick={p.onClick} aria-current={p.selected || undefined} className={`flex min-w-0 flex-1 cursor-pointer flex-col gap-0.5 text-left after:absolute after:inset-0 ${FOCUS}`}>
        <span className="flex h-5 w-full items-center gap-2">
          {p.priority && <span role="img" aria-label="Priority sender" className="-mr-1 flex shrink-0"><Icon name="user-star" size={16} tone="brand" /></span>}
          <span className={`min-w-0 truncate text-primary ${p.group ? "" : "flex-1"} ${text}`}>{p.sender}</span>
          {p.group && (
            <span className="flex flex-1 items-center">
              <span aria-label={`${p.group.more} more from this sender${p.group.open ? ", shown" : ""}`} className="flex shrink-0 items-center gap-0.5 rounded-pill bg-soft px-1.5 text-small text-brand-text">
                <Icon name="stack-2" size={14} tone="brand" />
                {p.group.more + 1}
              </span>
            </span>
          )}
          {(p.threadCount ?? 0) > 1 || indicators.length ? (
            <span className="flex items-center gap-1.5">
              {(p.threadCount ?? 0) > 1 && <span className="text-small text-secondary">{p.threadCount}</span>}
              {indicators.map((i) => (
                <Icon key={i} name={i} size={14} />
              ))}
            </span>
          ) : null}
          {p.due ? (
            <span className={`shrink-0 whitespace-nowrap rounded-pill px-2 text-small ${p.due.tone === "danger" ? "bg-danger-bg text-danger" : "bg-warning-bg text-warning"} ${p.quick ? (p.hover ? "hidden" : "group-hover:hidden group-focus-within:hidden") : ""}`}>{p.due.label}</span>
          ) : p.timeIcon ? (
            <span role="img" aria-label={p.timeIcon.label} className={`flex w-[58px] shrink-0 justify-end ${p.quick ? (p.hover ? "hidden" : "group-hover:hidden group-focus-within:hidden") : ""}`}><Icon name={p.timeIcon.icon} size={16} /></span>
          ) : (
            <span className={`w-[58px] shrink-0 text-right text-small text-secondary ${p.quick ? (p.hover ? "hidden" : "group-hover:hidden group-focus-within:hidden") : ""}`}>{p.time}</span>
          )}
          {p.quick && <span className={`w-[102px] shrink-0 ${p.hover ? "block" : "hidden group-hover:block"}`} aria-hidden />}
        </span>
        <span className={`truncate text-primary ${text}`}>{p.subject}</span>
        {p.density !== "compact" && (p.file ? <IconText icon="paperclip" text={p.file} truncate /> : <span className="truncate text-small text-secondary">{p.snippet}</span>)}
      </button>
      {p.quick && (
        <span className={`absolute right-4 top-3 z-10 gap-0.5 ${p.hover ? "flex" : "hidden group-hover:flex group-focus-within:flex"}`}>
          <IconButton icon="archive" label="Archive" size={24} onClick={p.quick.archive} />
          <IconButton icon="trash" label="Delete" size={24} onClick={p.quick.remove} />
          <IconButton icon="clock" label="Snooze" size={24} onClick={p.quick.snooze} />
          <IconButton icon="flag" label={p.flagged ? "Unflag" : "Flag"} size={24} pressed={p.flagged} onClick={p.quick.flag} />
        </span>
      )}
    </div>
  );
}
