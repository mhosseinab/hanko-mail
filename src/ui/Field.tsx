import { useId, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from "react";

// A labelled text input ("Field"): label small, box 40 high, padding 12/8, radius 8.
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
  /** The label is read by assistive tech but not drawn (the options already say what it is). */
  hideLabel?: boolean;
  /** The control, given the id to label it with. */
  children: (id: string) => ReactNode;
}

/** The label, box and message around a control. Called from a component body (it uses a hook). */
export function fieldShell({ label, error, disabled = false, hideLabel, children }: FieldShellProps) {
  const id = useId();
  return (
    <div className="flex w-full flex-col gap-1">
      <label htmlFor={id} className={`w-fit text-small ${hideLabel ? "sr-only" : disabled ? "text-muted" : "text-secondary"}`}>
        {label}
      </label>
      <div className={fieldBox(!!error, disabled)}>{children(id)}</div>
      {error && <span id={`${id}-error`} className="text-small text-danger">{error}</span>}
    </div>
  );
}

interface FieldProps {
  label: string;
  value: string;
  /** `unfinished`: a date typed in part, whose value is "". */
  onChange: (value: string, unfinished: boolean) => void;
  error?: string;
  disabled?: boolean;
  type?: "text" | "email" | "password" | "number" | "url" | "datetime-local" | "date" | "time";
  placeholder?: string;
  autoFocus?: boolean;
  onKeyDown?: (e: KeyboardEvent<HTMLInputElement>) => void;
  onBlur?: () => void;
  hideLabel?: boolean;
}

/** The browser's own calendar button and picker, in the theme's colours: the app's theme, or the computer's when none is set. */
const dateScheme = "scheme-light-dark in-data-[theme=light]:scheme-light in-data-[theme=dark]:scheme-dark";

export function Field({ label, value, onChange, error, disabled, type = "text", placeholder, autoFocus, onKeyDown, onBlur, hideLabel }: FieldProps) {
  const unfinished = useRef(false);
  const change = (el: HTMLInputElement) => {
    unfinished.current = el.validity.badInput;
    onChange(el.value, el.validity.badInput);
  };
  return fieldShell({
    label, error, disabled, hideLabel,
    children: (id) => (
        <input
          id={id}
          type={type}
          value={value}
          placeholder={placeholder}
          autoFocus={autoFocus}
          onKeyDown={onKeyDown}
          onBlur={onBlur}
          disabled={disabled}
          aria-invalid={!!error}
          aria-describedby={error ? `${id}-error` : undefined}
          onChange={(e) => change(e.target)}
          // Typing part of a date in an empty field leaves its value "", and the browser then tells no change.
          onKeyUp={(e) => type === "date" && e.currentTarget.validity.badInput !== unfinished.current && change(e.currentTarget)}
          className={`min-w-0 flex-1 bg-transparent text-ui outline-none placeholder:text-muted ${type.startsWith("date") ? dateScheme : ""} ${disabled ? "text-muted" : "text-primary"}`}
        />
    ),
  });
}

/** A title typed in place, at the title size with no box (the event dialog's title, frame 33); a
 * 2 px brand line under it shows the focus, as a field's border does. */
export function TitleField({ label, value, onChange, placeholder, autoFocus }: { label: string; value: string; onChange: (value: string) => void; placeholder: string; autoFocus?: boolean }) {
  const box = useRef<HTMLTextAreaElement>(null);
  // As tall as its lines (WebKitGTK has no field-sizing).
  useLayoutEffect(() => {
    const t = box.current;
    if (!t) return;
    t.style.height = "auto";
    // Not yet drawn (its window opens after this): one row until it is.
    if (t.scrollHeight > 0) t.style.height = `${t.scrollHeight}px`;
  }, [value]);
  return (
    <span className="flex w-full border-b-2 border-transparent focus-within:border-brand">
      {/* One line of text that wraps (frame 33): Enter adds no line break, and the box grows with it. */}
      <textarea
        ref={box}
        aria-label={label}
        value={value}
        rows={1}
        placeholder={placeholder}
        autoFocus={autoFocus}
        onChange={(e) => onChange(e.target.value.replace(/\n/g, " "))}
        onKeyDown={(e) => e.key === "Enter" && !e.ctrlKey && !e.metaKey && e.preventDefault()}
        className="w-full min-w-0 resize-none bg-transparent text-title text-primary outline-none overflow-hidden placeholder:text-muted"
      />
    </span>
  );
}
