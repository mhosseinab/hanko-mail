import type { MouseEvent, ReactNode } from "react";
import { Avatar } from "./Avatar";
import { FOCUS } from "./Button";
import { GroupCount } from "./GroupCount";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";
import type { Density } from "./MailRow";

// A sender group's row ("Sender group/Parent", frames 7c–7e). Closed, it is the newest message's
// row with the count beside the name, bold while any message in it is unread; open, it is the
// group's header: the name and the count once, "6 messages · 2 unread" under it, no date, and the
// rail from under the avatar down to the group's messages. Selected: bg/selected and a 3 px brand
// bar; focused adds a 2 px ring. Hover shows Mark all read, Archive all and Delete all in place of
// the date, never over the count: the name truncates first.

/** Padding and line 1's top, so a closed group is as high as a message row of the density. */
const pad: Record<Density, [string, string]> = { roomy: ["py-[19px]", "top-[19px]"], cozy: ["py-[13px]", "top-[13px]"], compact: ["py-1.5", "top-1.5"] };
/** A group's header is 68 high in every density. */
export const GROUP_HEADER_HEIGHT = 68;

interface GroupRowProps {
  sender: string;
  initials: string;
  brand?: string;
  count: number;
  open: boolean;
  /** The newest message, shown while the group is closed. */
  subject: string;
  snippet: string;
  time: string;
  /** Under the name of an open group: "6 messages · 2 unread". */
  meta: string;
  unread: boolean;
  selected?: boolean;
  checked?: boolean;
  /** Draw the hover state without the pointer. */
  hover?: boolean;
  density?: Density;
  onClick: (e: MouseEvent) => void;
  onToggle: () => void;
  onCheck?: () => void;
  actions: { markRead: () => void; archive: () => void; remove: () => void };
}

/** The end of line 1: the count, then the date, or the actions on hover. `ghost` keeps its room in the text. */
function Trail({ p, ghost }: { p: GroupRowProps; ghost?: boolean }) {
  const onHover = p.hover ? "flex" : "hidden group-hover:flex group-has-focus-visible:flex";
  const offHover = p.hover ? "hidden" : "group-hover:hidden group-has-focus-visible:hidden";
  const actions: ReactNode = ghost ? <span className="w-20" /> : (
    <>
      <IconButton icon="check" label="Mark all read" size={24} onClick={p.actions.markRead} />
      <IconButton icon="archive" label="Archive all" size={24} onClick={p.actions.archive} />
      <IconButton icon="trash" label="Delete all" size={24} onClick={p.actions.remove} />
    </>
  );
  return (
    <span aria-hidden={ghost || undefined} className={`flex h-6 shrink-0 items-center gap-2 ${ghost ? "invisible" : ""}`}>
      <GroupCount count={p.count} open={p.open} sender={p.sender} onToggle={p.onToggle} ghost={ghost} />
      {!p.open && <span className={`min-w-[58px] whitespace-nowrap text-right text-small text-secondary ${offHover}`}>{p.time}</span>}
      <span className={`pointer-events-auto items-center gap-1 ${onHover}`}>{actions}</span>
    </span>
  );
}

export function GroupRow(p: GroupRowProps) {
  const [py, top] = p.open ? ["py-3", "top-3"] : pad[p.density ?? "cozy"];
  const strong = p.unread || p.selected;
  const back = p.selected || p.checked ? "bg-selected" : p.hover ? "bg-subtle" : "bg-surface hover:bg-subtle";
  const circle = p.checked ? (
    <span className="inline-flex size-8 shrink-0 items-center justify-center rounded-pill bg-brand" aria-label="Selected">
      <Icon name="check" size={16} tone="on-accent" />
    </span>
  ) : (
    <Avatar initials={p.initials} brand={p.brand} />
  );
  return (
    <div className={`group relative flex w-full items-center gap-3 px-4 ${py} ${back}`}>
      {p.selected && <span className="absolute inset-y-0 left-0 w-[3px] bg-brand" />}
      {p.open && <span className="absolute bottom-0 left-[31px] top-[54px] w-0.5 bg-muted/40" />}
      {p.onCheck ? (
        <button type="button" onClick={p.onCheck} aria-pressed={!!p.checked} aria-label={p.checked ? "Deselect" : "Select"} className={`relative z-10 shrink-0 cursor-pointer rounded-pill ${FOCUS}`}>
          {circle}
        </button>
      ) : (
        circle
      )}
      <button type="button" onClick={p.onClick} aria-expanded={p.open} aria-current={p.selected || undefined} className="flex min-w-0 flex-1 cursor-pointer flex-col gap-0.5 text-left outline-none after:absolute after:inset-0.5 after:rounded-2 focus-visible:after:outline-2 focus-visible:after:outline-solid focus-visible:after:outline-focus">
        <span className="flex h-6 w-full items-center gap-2">
          <span className={`min-w-0 flex-1 truncate text-primary ${strong || p.open ? "text-strong" : "text-ui"}`}>{p.sender}</span>
          <Trail p={p} ghost />
        </span>
        {p.open ? (
          <span className="truncate text-small text-secondary">{p.meta}</span>
        ) : (
          <>
            <span className={`truncate text-primary ${strong ? "text-strong" : "text-ui"}`}>{p.subject}</span>
            {p.density !== "compact" && <span className="truncate text-small text-secondary">{p.snippet}</span>}
          </>
        )}
      </button>
      <span className={`pointer-events-none absolute right-4 z-10 flex ${top}`}>
        <Trail p={p} />
      </span>
    </div>
  );
}
