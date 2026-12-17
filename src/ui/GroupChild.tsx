import type { MouseEvent } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";

// A message of an open sender group ("Sender group/Child", frames 7d–7f): in the group's tinted
// block, indented to the sender's name, joined to the avatar by the rail. Subject, snippet and date
// only; unread: an 8 px brand dot in the gutter and a strong subject. Selected: bg/selected and a
// 3 px brand bar; focused adds a 2 px ring; hover lifts it to bg/surface and shows Archive, Delete
// and Snooze in place of the date. The first adds the block's 4 px top, the last its 4 px bottom
// and the line under it. "Show all" ends a long group's block instead.

/** A child row's height; the first and the last of a block add the block's padding (and line). */
export const childHeight = (first: boolean, last: boolean) => 60 + (first ? 4 : 0) + (last ? 5 : 0);

/** The block's edges and the rail, shared with "Show all": `last` ends the rail at the middle of the row. */
const block = (first: boolean, last: boolean) => `${first ? "pt-1" : ""} ${last ? "border-b border-border pb-1" : ""}`;
/** The rail, from the row's top to the end of the block's line `end` (its middle in the last row). */
function Rail({ end }: { end: string }) {
  return <span className={`pointer-events-none absolute left-[31px] top-0 w-0.5 bg-muted/40 ${end}`} />;
}

interface GroupChildProps {
  subject: string;
  snippet: string;
  time: string;
  unread: boolean;
  selected?: boolean;
  hover?: boolean;
  first: boolean;
  last: boolean;
  onClick: (e: MouseEvent) => void;
  actions: { archive: () => void; remove: () => void; snooze: () => void };
}

export function GroupChild(p: GroupChildProps) {
  const back = p.selected ? "bg-selected" : p.hover ? "bg-surface" : "bg-subtle hover:bg-surface";
  const onHover = p.hover ? "flex" : "hidden group-hover:flex group-has-focus-visible:flex";
  const offHover = p.hover ? "hidden" : "group-hover:hidden group-has-focus-visible:hidden";
  return (
    <div className={`relative flex w-full flex-col bg-subtle ${block(p.first, p.last)}`}>
      <div className={`group relative flex h-[60px] w-full items-start px-4 py-2 ${back}`}>
        {p.selected && <span className="absolute inset-y-0 left-0 w-[3px] bg-brand" />}
        <span className="flex h-6 w-11 shrink-0 items-center justify-end pr-2.5">{p.unread && <span role="img" aria-label="Unread" className="size-2 rounded-pill bg-brand" />}</span>
        <button type="button" onClick={p.onClick} aria-current={p.selected || undefined} className="flex min-w-0 flex-1 cursor-pointer flex-col gap-0.5 text-left outline-none after:absolute after:inset-0.5 after:rounded-2 focus-visible:after:outline-2 focus-visible:after:outline-solid focus-visible:after:outline-focus">
          <span className="flex h-6 w-full items-center gap-2">
            <span className={`min-w-0 flex-1 truncate text-primary ${p.unread ? "text-strong" : "text-ui"}`}>{p.subject}</span>
            <span className={`shrink-0 whitespace-nowrap text-small text-secondary ${offHover}`}>{p.time}</span>
            <span className={`w-20 shrink-0 ${onHover}`} aria-hidden />
          </span>
          <span className="truncate text-small text-secondary">{p.snippet}</span>
        </button>
        <span className={`absolute right-4 top-2 z-10 h-6 items-center gap-1 ${onHover}`}>
          <IconButton icon="archive" label="Archive" size={24} onClick={p.actions.archive} />
          <IconButton icon="trash" label="Delete" size={24} onClick={p.actions.remove} />
          <IconButton icon="clock" label="Snooze" size={24} onClick={p.actions.snooze} />
        </span>
      </div>
      <Rail end={p.last ? (p.first ? "h-[34px]" : "h-[30px]") : "bottom-0"} />
    </div>
  );
}

/** "Show all 23" ending a long group's block ("Sender group/Show all", frame 7e): text from the
 * name's edge, in the brand's text colour, with a chevron; it opens the rest of the group in place. */
export const SHOW_ALL_HEIGHT = 41;
export function ShowAllRow({ count, onClick }: { count: number; onClick: () => void }) {
  return (
    <div className={`relative flex w-full flex-col bg-subtle ${block(false, true)}`}>
      <button type="button" onClick={onClick} className={`flex h-9 w-full cursor-pointer items-center gap-1 pl-[60px] pr-4 text-left ${FOCUS}`}>
        <span className="text-label text-brand-text">{`Show all ${count}`}</span>
        <Icon name="chevron-down" size={16} tone="brand" />
      </button>
      <Rail end="h-[18px]" />
    </div>
  );
}
