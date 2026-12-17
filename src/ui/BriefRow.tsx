import { FOCUS } from "./Button";

/** One message of a sender's mail in the reading pane (frame 7b): a 6 px dot when unread, the subject
 * (strong when unread), the snippet under it and the time on the right; a line under it. 64 high. */
export function BriefRow({ subject, snippet, time, unread, onClick }: { subject: string; snippet: string; time: string; unread: boolean; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className={`flex h-16 w-full cursor-pointer items-start gap-2.5 border-b border-border pb-2 pt-3.5 text-left hover:bg-subtle ${FOCUS}`}>
      <span className="flex h-5 w-1.5 shrink-0 items-center">{unread && <span role="img" aria-label="Unread" className="size-1.5 rounded-pill bg-brand" />}</span>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className={`truncate text-primary ${unread ? "text-strong" : "text-ui"}`}>{subject}</span>
        <span className="truncate text-small text-secondary">{snippet}</span>
      </span>
      <span className="flex h-5 shrink-0 items-center text-small text-secondary">{time}</span>
    </button>
  );
}
