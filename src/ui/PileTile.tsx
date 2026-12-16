import { FOCUS } from "./Button";
import { Icon, type IconName } from "./Icon";

// A stack of mail that does not need you today: a card with two cards peeking out behind it, its
// icon, a count and what it is. Opens what it counts.
export function PileTile({ icon, count, label, onClick }: { icon: IconName; count: number; label: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className={`relative h-14 w-[220px] shrink-0 cursor-pointer text-left ${FOCUS} rounded-3`}>
      <span aria-hidden="true" className="absolute inset-0 translate-x-1 -translate-y-1.5 rotate-[2.5deg] rounded-3 border border-border bg-subtle" />
      <span aria-hidden="true" className="absolute inset-0 translate-x-0.5 -translate-y-0.5 -rotate-[1.5deg] rounded-3 border border-border bg-surface" />
      <span className="relative flex size-full items-center gap-3 rounded-3 border border-border bg-surface px-4">
        <Icon name={icon} size={20} />
        <span className="text-subject text-primary">{count}</span>
        <span className="text-ui text-secondary">{label}</span>
      </span>
    </button>
  );
}
