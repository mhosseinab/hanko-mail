import { FOCUS } from "./Button";
import { Icon } from "./Icon";
import { Spinner } from "./Spinner";

interface WorkButtonProps {
  /** The accessible name: what goes on. */
  label: string;
  /** It is over, while its list is still open. */
  done: boolean;
  size: 40 | 44;
  expanded: boolean;
  onClick: () => void;
}

/** What goes on in the background, as a turning ring alone, where there is no room for its line; it opens the same list. */
export function WorkButton({ label, done, size, expanded, onClick }: WorkButtonProps) {
  return (
    <button type="button" aria-label={label} title={label} aria-haspopup="dialog" aria-expanded={expanded} onClick={onClick}
      className={`inline-flex shrink-0 cursor-pointer items-center justify-center rounded-3 hover:bg-subtle ${size === 44 ? "size-11" : "size-10"} ${expanded ? "bg-subtle" : ""} ${FOCUS}`}>
      {done ? <Icon name="check" size={18} tone="secondary" /> : <Spinner />}
    </button>
  );
}
