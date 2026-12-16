import { Icon, type IconName } from "./Icon";
import { IconButton } from "./IconButton";

// A small warning-toned chip with an icon, a short text and a remove button: the composer's
// "Remind me … if no reply".
export function InfoChip({ icon, text, removeLabel, onRemove }: { icon: IconName; text: string; removeLabel: string; onRemove: () => void }) {
  return (
    <span className="flex h-7 shrink-0 items-center gap-1.5 rounded-pill bg-warning-bg pl-2.5 pr-0.5 text-small text-warning">
      <Icon name={icon} size={14} tone="warning" />
      <span className="whitespace-nowrap">{text}</span>
      <IconButton icon="x" label={removeLabel} size={24} onClick={onRemove} />
    </span>
  );
}
