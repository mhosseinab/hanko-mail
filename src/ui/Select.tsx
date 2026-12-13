import { useRef, useState } from "react";
import { fieldShell } from "./Field";
import { Icon } from "./Icon";
import { Menu, MenuItem } from "./Menu";

/** A field with a chevron that picks one of a few values (Field with "Chevron" on). It opens the
 * app's menu, as the search filters do, as wide as the field; arrows move, enter picks. */
interface SelectProps<T extends string> {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
  disabled?: boolean;
  error?: string;
  /** Takes the focus when it appears. */
  autoFocus?: boolean;
  hideLabel?: boolean;
}

export function Select<T extends string>({ label, value, options, onChange, disabled, error, autoFocus, hideLabel }: SelectProps<T>) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const shown = options.find((o) => o.value === value)?.label ?? "";
  return fieldShell({
    label, disabled, error, hideLabel,
    children: (id) => (
        <>
          <button
            ref={anchor}
            id={id}
            type="button"
            aria-haspopup="menu"
            aria-expanded={open}
            disabled={disabled}
            autoFocus={autoFocus}
            onClick={() => setOpen(true)}
            onKeyDown={(e) => e.key === "ArrowDown" && (e.preventDefault(), setOpen(true))}
            className={`flex min-h-6 min-w-0 flex-1 cursor-pointer items-center gap-2 text-left text-ui outline-none disabled:cursor-default ${disabled ? "text-muted" : "text-primary"}`}
          >
            <span className="min-w-0 flex-1 truncate">{shown}</span>
            <Icon name="chevron-down" size={16} />
          </button>
          <Menu anchor={anchor} open={open} onClose={() => setOpen(false)} label={label} width={Math.max(160, anchor.current?.parentElement?.offsetWidth ?? 0)}>
            {options.map((o) => (
              <MenuItem key={o.value} label={o.label} selected={o.value === value} onSelect={() => (setOpen(false), onChange(o.value))} />
            ))}
          </Menu>
        </>
    ),
  });
}
