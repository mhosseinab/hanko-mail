import type { Ref } from "react";
import { fieldShell } from "./Field";
import { Icon } from "./Icon";

/** A field that looks like Select but opens a picker of its own (a popover) to choose the value. */
interface ChoiceFieldProps {
  label: string;
  value: string;
  placeholder: string;
  expanded: boolean;
  onOpen: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
}

export function ChoiceField({ label, value, placeholder, expanded, onOpen, buttonRef }: ChoiceFieldProps) {
  return fieldShell({
    label,
    children: (id) => (
      <button ref={buttonRef} id={id} type="button" aria-haspopup="dialog" aria-expanded={expanded} onClick={onOpen} className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left text-ui outline-none">
        <span className={`min-w-0 flex-1 truncate ${value ? "text-primary" : "text-muted"}`}>{value || placeholder}</span>
        <Icon name="chevron-down" size={16} />
      </button>
    ),
  });
}
