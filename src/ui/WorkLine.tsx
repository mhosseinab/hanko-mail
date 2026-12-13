import { FOCUS } from "./Button";
import { Icon } from "./Icon";
import { Spinner } from "./Spinner";

interface WorkLineProps {
  title: string;
  /** How far it is ("1,240 of 5,000"), on its own line so that a long title never pushes it out. */
  count?: string;
  /** How much more goes on at the same time. */
  others: number;
  /** One line high, below another line: the others stand beside the title, the count is left to the list. */
  tight?: boolean;
  expanded: boolean;
  onClick: () => void;
}

/** What goes on, said in one line: "Syncing Personal, 1,240 of 5,000, 2 more". */
export const workName = (title: string, count: string | undefined, others: number) => [title, count, others && `${others} more`].filter(Boolean).join(", ");

/** What goes on in the background, at the foot of the navigation; it opens the list of all of it. */
export function WorkLine({ title, count, others, tight, expanded, onClick }: WorkLineProps) {
  const more = others > 0 && <span className="shrink-0">{`+${others}`}</span>;
  return (
    <button type="button" aria-label={workName(title, tight ? undefined : count, others)} aria-haspopup="dialog" aria-expanded={expanded} onClick={onClick}
      className={`flex w-full cursor-pointer flex-col justify-center rounded-3 pl-3 pr-2 text-left text-small text-secondary hover:bg-subtle ${tight ? "h-[22px]" : "h-11"} ${expanded ? "bg-subtle" : ""} ${FOCUS}`}>
      <span className="flex w-full items-center gap-2">
        <Spinner />
        <span className="min-w-0 flex-1 truncate">{title}</span>
        {tight && more}
        <span className="inline-flex shrink-0"><Icon name="chevron-down" size={14} /></span>
      </span>
      {!tight && (count || more) && <span className="flex gap-1 whitespace-nowrap pl-[22px]">{count}{count && more && <span>·</span>}{more}</span>}
    </button>
  );
}
