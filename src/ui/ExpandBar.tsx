import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** A collapsed part that opens on click: "2 earlier messages · Alex, Theo" (Figma 7:491): subtle, radius 8, padding 12/6. */
/** `compact`: 32 high, as in the narrow conversation (R02, 18:2144). */
export function ExpandBar({ label, detail, expanded, onToggle, node, compact }: { label: string; detail?: string; expanded: boolean; onToggle: () => void; node?: string; compact?: boolean }) {
  return (
    <button data-node={node} type="button" aria-expanded={expanded} onClick={onToggle} className={`flex ${compact ? "h-8" : "h-[34px]"} w-full cursor-pointer items-center gap-2 rounded-3 bg-subtle px-3 text-left hover:bg-selected ${FOCUS}`}>
      <Icon name={expanded ? "chevron-down" : "chevron-right"} size={14} />
      <span className="text-small text-secondary">{label}</span>
      <span className="flex-1" />
      {detail && <span className="text-small text-secondary">{detail}</span>}
    </button>
  );
}
