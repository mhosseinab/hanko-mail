import { useId } from "react";
import { FOCUS } from "./Button";

/** The six calendar colours (src/design/tokens.css), as the dot before a calendar's name. */
const DOTS = ["bg-cal-0", "bg-cal-1", "bg-cal-2", "bg-cal-3", "bg-cal-4", "bg-cal-5"];

/** One choice of a few side by side ("Choice chip": Yes, Maybe, No): 32 high, a pill; the chosen one
 * is tinted in the brand colour and pressed. `hue` puts a calendar's colour dot before the label;
 * a disabled one cannot be chosen. `note` describes it to assistive tech without being shown. */
export function ChoiceChip({ label, chosen, onClick, hue, disabled, note }: { label: string; chosen: boolean; onClick: () => void; hue?: number; disabled?: boolean; note?: string }) {
  const id = useId();
  const look = chosen ? "bg-selected text-brand-text" : `border border-border bg-surface ${disabled ? "text-muted" : "text-primary hover:bg-subtle"}`;
  return (
    <>
      <button type="button" aria-pressed={chosen} aria-describedby={note ? id : undefined} disabled={disabled} onClick={disabled ? undefined : onClick}
        className={`inline-flex h-8 shrink-0 items-center gap-2 rounded-pill px-3.5 text-ui ${disabled ? "cursor-not-allowed" : "cursor-pointer"} ${look} ${FOCUS}`}>
        {hue !== undefined && <span aria-hidden="true" className={`size-2 shrink-0 rounded-pill ${DOTS[((hue % 6) + 6) % 6]}`} />}
        {label}
      </button>
      {note && <span id={id} className="sr-only">{note}</span>}
    </>
  );
}
