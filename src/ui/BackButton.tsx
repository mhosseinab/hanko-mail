import { FOCUS } from "./Button";
import { Icon } from "./Icon";

/** "← History": back to the list a detail was opened from. */
export function BackButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className={`flex w-fit cursor-pointer items-center gap-1.5 rounded-2 text-ui text-secondary hover:text-primary ${FOCUS}`}>
      <Icon name="arrow-left" size={16} />{label}
    </button>
  );
}
