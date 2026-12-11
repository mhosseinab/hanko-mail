import { useRef, type KeyboardEvent, type ReactNode } from "react";
import { Field } from "../ui/Field";

/** A filter field over grouped choices, with an optional note.
 * The field has the focus first; Down and Up go through the field and the choices, Enter in the
 * field runs `onSubmit` (the first match, or "Create label"). */
interface PickerProps {
  label: string;
  query: string;
  onQuery: (q: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  note?: string;
  width?: number;
  /** Its own border and ground; off inside a popover, which has them. */
  framed?: boolean;
  /** The field takes the focus when shown (off on the gallery page). */
  autoFocus?: boolean;
  children: ReactNode;
}

const STOPS = 'input,[role="menuitem"],[role="menuitemcheckbox"]';

export function Picker({ label, query, onQuery, onSubmit, placeholder, note, width = 400, framed = true, autoFocus = true, children }: PickerProps) {
  const root = useRef<HTMLDivElement>(null);
  const onKey = (e: KeyboardEvent) => {
    const stops = [...(root.current?.querySelectorAll<HTMLElement>(STOPS) ?? [])];
    const at = stops.indexOf(document.activeElement as HTMLElement);
    const go = (i: number) => (e.preventDefault(), stops[(i + stops.length) % stops.length]?.focus());
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at - 1);
    else if (e.key === "Enter" && at === 0 && onSubmit) (e.preventDefault(), onSubmit());
  };
  return (
    <div ref={root} onKeyDown={onKey} className={`flex min-h-0 flex-col gap-1 ${framed ? "rounded-4 border border-border bg-surface p-2" : ""}`} style={framed ? { width } : undefined}>
      <div className="p-2">
        <Field label={label} value={query} onChange={onQuery} placeholder={placeholder} autoFocus={autoFocus} />
      </div>
      {/* The choices are a menu of their own; the field and the note sit beside it in the picker. */}
      <div role="menu" aria-label={`${label}: choices`} className="flex min-h-0 flex-col gap-1 overflow-y-auto">
        {children}
      </div>
      {note && (
        <p className="m-0 flex min-h-[34px] items-center px-3 text-small text-muted">
          {note}
        </p>
      )}
    </div>
  );
}
