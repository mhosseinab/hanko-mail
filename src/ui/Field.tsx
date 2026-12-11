import { useId, type KeyboardEvent, type ReactNode } from "react";

// A labelled text input (Figma "Field", 35:3489): label small, box 40 high, padding 12/8, radius 8.
// States: default, focused (2 px brand), error (1.5 px danger and a message), disabled.

/** The box of a field, shared with Select. */
function fieldBox(error: boolean, disabled: boolean) {
  const border = error ? "border-[1.5px] border-danger" : "border border-border focus-within:border-2 focus-within:border-brand";
  return `flex h-10 items-center gap-2 rounded-3 px-3 ${border} ${disabled ? "bg-subtle" : "bg-surface"}`;
}

interface FieldShellProps {
  label: string;
  error?: string;
  disabled?: boolean;
  node?: string;
  parts?: { label?: string; box?: string; message?: string };
  /** The label is read by assistive tech but not drawn (the options already say what it is). */
  hideLabel?: boolean;
  /** The control, given the id to label it with. */
  children: (id: string) => ReactNode;
}

/** The label, box and message around a control. Called from a component body (it uses a hook). */
export function fieldShell({ label, error, disabled = false, node, parts = {}, hideLabel, children }: FieldShellProps) {
  const id = useId();
  return (
    <div data-node={node} className="flex w-full flex-col gap-1">
      <label data-node={parts.label} htmlFor={id} className={`w-fit text-small ${hideLabel ? "sr-only" : disabled ? "text-muted" : "text-secondary"}`}>
        {label}
      </label>
      <div data-node={parts.box} className={fieldBox(!!error, disabled)}>{children(id)}</div>
      {error && <span data-node={parts.message} className="text-small text-danger">{error}</span>}
    </div>
  );
}

interface FieldProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  error?: string;
  disabled?: boolean;
  type?: "text" | "email" | "password" | "number" | "url" | "datetime-local";
  placeholder?: string;
  autoFocus?: boolean;
  onKeyDown?: (e: KeyboardEvent<HTMLInputElement>) => void;
  node?: string;
}

export function Field({ label, value, onChange, error, disabled, type = "text", placeholder, autoFocus, onKeyDown, node }: FieldProps) {
  return fieldShell({
    label, error, disabled, node,
    children: (id) => (
        <input
          id={id}
          type={type}
          value={value}
          placeholder={placeholder}
          autoFocus={autoFocus}
          onKeyDown={onKeyDown}
          disabled={disabled}
          aria-invalid={!!error}
          onChange={(e) => onChange(e.target.value)}
          className={`min-w-0 flex-1 bg-transparent text-ui outline-none placeholder:text-muted ${disabled ? "text-muted" : "text-primary"}`}
        />
    ),
  });
}
