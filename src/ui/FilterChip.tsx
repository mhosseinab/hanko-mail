import { forwardRef } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

// A filter of a search ("Ask/Filter chip"): pressing it changes it, the cross takes it away.
interface FilterChipProps {
  label: string;
  /** Taller, with room around it for a finger (the narrow layout). */
  touch?: boolean;
  open?: boolean;
  /** Opens its editor; a filter that is only on or off has none. */
  onEdit?: () => void;
  onRemove: () => void;
}

export const FilterChip = forwardRef<HTMLSpanElement, FilterChipProps>(function FilterChip({ label, touch, open, onEdit, onRemove }, ref) {
  const reach = touch ? "before:absolute before:inset-x-0 before:-inset-y-1" : "";
  return (
    <span ref={ref} className={`inline-flex min-w-0 max-w-full items-center rounded-2 bg-subtle text-small text-primary ${touch ? "h-9" : "h-[26px]"}`}>
      {onEdit ? (
        <button type="button" aria-label={`Change ${label}`} aria-haspopup="dialog" aria-expanded={open} title={label} onClick={onEdit} className={`relative flex h-full min-w-0 cursor-pointer items-center rounded-2 pl-2 pr-1 hover:text-brand-text ${reach} ${FOCUS}`}>
          <span className="truncate">{label}</span>
        </button>
      ) : (
        <span className="truncate pl-2 pr-1">{label}</span>
      )}
      <button type="button" aria-label={`Remove filter ${label}`} onClick={onRemove} className={`relative flex h-full shrink-0 cursor-pointer items-center justify-center rounded-2 hover:bg-selected ${touch ? "w-11" : "w-[26px]"} ${reach} ${FOCUS}`}>
        <Icon name="x" size={14} />
      </button>
    </span>
  );
});
