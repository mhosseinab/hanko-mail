import { fieldShell } from "./Field";
import { Icon } from "./Icon";

/** A field with a chevron that picks one of a few values (Field with "Chevron" on). Keyboard: arrows change it. */
interface SelectProps<T extends string> {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
  disabled?: boolean;
  error?: string;
  /** Takes the focus when it appears. */
  autoFocus?: boolean;
  node?: string;
  /** Figma nodes of the label and the box, for the visual checks. */
  parts?: { label?: string; box?: string; message?: string };
  hideLabel?: boolean;
}

export function Select<T extends string>({ label, value, options, onChange, disabled, error, autoFocus, node, parts, hideLabel }: SelectProps<T>) {
  return fieldShell({
    label, disabled, error, node, parts, hideLabel,
    children: (id) => (
        <>
          <select
            id={id}
            value={value}
            disabled={disabled}
            autoFocus={autoFocus}
            onChange={(e) => onChange(e.target.value as T)}
            className={`min-w-0 flex-1 cursor-pointer appearance-none bg-transparent text-ui outline-none ${disabled ? "text-muted" : "text-primary"}`}
          >
            {options.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>
          <Icon name="chevron-down" size={16} />
        </>
    ),
  });
}
