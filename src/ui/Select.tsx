import { useRef, useState } from "react";
import { fieldShell } from "./Field";
import { Icon, type IconName } from "./Icon";
import { Menu, MenuItem } from "./Menu";

/** A field with a chevron that picks one of a few values (Field with "Chevron" on). It opens the
 * app's menu, as the search filters do: as wide as its options need and at least as wide as the
 * field, 6 below it and aligned to its right edge (frame 1a); arrows move, enter picks. An option
 * may carry an icon and a grey second line; the chosen one is in the accent colour, ticked. */
interface SelectOption<T extends string> {
  value: T;
  label: string;
  icon?: IconName;
  /** A second line under the label ("People, not newsletters or notices"). */
  description?: string;
}
interface SelectProps<T extends string> {
  label: string;
  value: T;
  options: SelectOption<T>[];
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
  // The menu lines up with the field's box, not the button inside its padding.
  const box = useRef<HTMLElement | null>(null);
  const shown = options.find((o) => o.value === value)?.label ?? "";
  return fieldShell({
    label, disabled, error, hideLabel,
    children: (id) => (
        <>
          <button
            ref={(b) => {
              anchor.current = b;
              box.current = b?.parentElement ?? null;
            }}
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
          <Menu anchor={box} open={open} onClose={() => setOpen(false)} label={label} placement="bottom-end" gap={6} minWidth={Math.max(160, box.current?.offsetWidth ?? 0)}>
            {options.map((o) => (
              <MenuItem key={o.value} label={o.label} icon={o.icon} detail={o.description} selected={o.value === value} onSelect={() => (setOpen(false), onChange(o.value))} />
            ))}
          </Menu>
        </>
    ),
  });
}
