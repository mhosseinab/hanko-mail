import { FOCUS } from "./Button";

/** One choice of a few side by side ("Choice chip": Yes, Maybe, No): 32 high, a pill; the chosen one
 * is tinted in the brand colour and pressed. */
export function ChoiceChip({ label, chosen, onClick }: { label: string; chosen: boolean; onClick: () => void }) {
  const look = chosen ? "bg-selected text-brand-text" : "border border-border bg-surface text-primary hover:bg-subtle";
  return (
    <button type="button" aria-pressed={chosen} onClick={onClick} className={`inline-flex h-8 shrink-0 cursor-pointer items-center rounded-pill px-3.5 text-ui ${look} ${FOCUS}`}>
      {label}
    </button>
  );
}
