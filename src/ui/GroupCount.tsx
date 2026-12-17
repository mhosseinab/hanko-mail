import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A sender group's count ("Sender group/Count", frame 7c): the stack, how many, and a chevron that
 * turns over while the group is open; 24 high, radius 999, on the accent's soft fill. A button that
 * opens and closes the group. `ghost` keeps the same room in a row's text, unseen and unnamed. */
export function GroupCount({ count, open, sender, onToggle, ghost }: { count: number; open: boolean; sender: string; onToggle?: () => void; ghost?: boolean }) {
  const look = "flex h-6 shrink-0 items-center gap-1 rounded-pill bg-soft pl-2 pr-1";
  const inner = (
    <>
      <Icon name="stack-2" size={16} tone="brand" />
      <span className="text-label text-brand-text">{count}</span>
      <span className={`flex ${open ? "rotate-180" : ""}`}>
        <Icon name="chevron-down" size={16} tone="brand" />
      </span>
    </>
  );
  if (ghost) return <span aria-hidden className={`invisible ${look}`}>{inner}</span>;
  return (
    <button type="button" aria-expanded={open} aria-label={`${open ? "Hide" : "Show"} ${count} messages from ${sender}`} onClick={onToggle} className={`pointer-events-auto cursor-pointer ${look} ${FOCUS}`}>
      {inner}
    </button>
  );
}
