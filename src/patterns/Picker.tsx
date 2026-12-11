import { useRef, type KeyboardEvent, type ReactNode } from "react";
import { Field } from "../ui/Field";

/** A filter field over grouped choices, with an optional note (Figma 31:3173 move, 41:4121 labels).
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
  node?: string;
  parts?: { field?: string; note?: string };
  children: ReactNode;
}

const STOPS = 'input,[role="menuitem"],[role="menuitemcheckbox"]';

export function Picker({ label, query, onQuery, onSubmit, placeholder, note, width = 400, framed = true, autoFocus = true, node, parts = {}, children }: PickerProps) {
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
    <div ref={root} data-node={framed ? node : undefined} onKeyDown={onKey} className={`flex flex-col gap-1 ${framed ? "rounded-4 border border-border bg-surface p-2" : ""}`} style={framed ? { width } : undefined}>
      <div className="p-2">
        <Field label={label} value={query} onChange={onQuery} placeholder={placeholder} autoFocus={autoFocus} node={parts.field} />
      </div>
      {/* The choices are a menu of their own; the field and the note sit beside it in the picker. */}
      <div role="menu" aria-label={`${label}: choices`} className="flex flex-col gap-1">
        {children}
      </div>
      {note && (
        <p data-node={parts.note} className="m-0 flex min-h-[34px] items-center px-3 text-small text-muted">
          {note}
        </p>
      )}
    </div>
  );
}
