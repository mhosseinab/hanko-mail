import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** The quiet line under a sender's row for their read mail ("Folded read mail", frame 7b): 32 high,
 * a 12 px stack and small text from the row's text column, a line under it. Opens and folds the mail. */
export function FoldLine({ label, open, onClick }: { label: string; open: boolean; onClick: () => void }) {
  return (
    <button type="button" aria-expanded={open} onClick={onClick} className={`flex h-8 w-full cursor-pointer items-center gap-2 border-b border-border bg-surface pl-[60px] pr-4 text-left hover:bg-subtle ${FOCUS}`}>
      <Icon name="stack-2" size={12} tone="brand" />
      <span className="min-w-0 truncate text-small leading-[normal] text-secondary">{label}</span>
    </button>
  );
}
