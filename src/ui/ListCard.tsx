import { FOCUS } from "./Button";

/** A choice in a list of cards (the signatures, 28:2265): title and a line under it; the chosen one tinted. */
export function ListCard({ title, detail, selected, onClick, node }: { title: string; detail?: string; selected?: boolean; onClick: () => void; node?: string }) {
  return (
    <button
      data-node={node}
      type="button"
      aria-pressed={selected}
      onClick={onClick}
      className={`flex min-h-[66px] w-full cursor-pointer flex-col justify-center gap-1 rounded-3 px-4 text-left ${selected ? "bg-selected" : "border border-border bg-surface hover:bg-subtle"} ${FOCUS}`}
    >
      <span className="truncate text-strong text-primary">{title}</span>
      {detail && <span className="truncate text-small text-secondary">{detail}</span>}
    </button>
  );
}
