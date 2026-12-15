import { FOCUS } from "./Button";

// Text with numbered citations ("… by Friday at 15:00. [1]"): each number is a button that opens
// the message it stands for.

type CitedTone = "primary" | "secondary";
type CitedVariant = "body" | "ui" | "heading";

const variants: Record<CitedVariant, string> = { body: "text-body", ui: "text-ui", heading: "text-heading" };
const tones: Record<CitedTone, string> = { primary: "text-primary", secondary: "text-secondary" };

export function CitedParts({ parts, onCite }: { parts: (string | number)[]; onCite: (n: number) => void }) {
  return parts.map((p, i) =>
    typeof p === "number" ? (
      <button key={i} type="button" onClick={() => onCite(p)} aria-label={`Source ${p}`} className={`ml-2 cursor-pointer rounded-1 text-inherit hover:text-brand-text ${FOCUS}`}>
        [{p}]
      </button>
    ) : (
      <span key={i}>{p}</span>
    ),
  );
}

export function CitedText({ parts, variant = "body", tone = "primary", onCite }: { parts: (string | number)[]; variant?: CitedVariant; tone?: CitedTone; onCite: (n: number) => void }) {
  return <p className={`m-0 ${variants[variant]} ${tones[tone]}`}><CitedParts parts={parts} onCite={onCite} /></p>;
}
