import { forwardRef } from "react";

// Text that is sent to a model, its placeholders ([Person 1], [EMAIL_1]) set off. Pointing at one
// shows what it stands for; that stays on this computer (D11, 14:1914). Editable as plain text only:
// nothing pasted in can bring markup along.

const PLACEHOLDER = /(\[[A-Za-z]+[ _]\d+\])/g;

interface MaskedTextProps {
  text: string;
  hidden?: { placeholder: string; value: string }[];
  editable?: boolean;
  label: string;
  node?: string;
}

export const MaskedText = forwardRef<HTMLPreElement, MaskedTextProps>(function MaskedText({ text, hidden = [], editable, label, node }, ref) {
  return (
    <pre
      ref={ref}
      data-node={node}
      contentEditable={editable ? "plaintext-only" : undefined}
      suppressContentEditableWarning
      role={editable ? "textbox" : undefined}
      aria-multiline={editable || undefined}
      aria-label={label}
      onKeyDown={(e) => e.key !== "Escape" && e.stopPropagation()}
      className="m-0 whitespace-pre-wrap font-sans text-body text-primary outline-none"
    >
      {text.split(PLACEHOLDER).map((part, i) => {
        if (i % 2 === 0) return part;
        const stands = hidden.find((h) => h.placeholder === part)?.value;
        return (
          <mark key={i} title={stands ? `Stands for: ${stands}` : undefined} className="bg-transparent text-primary underline decoration-muted decoration-dotted underline-offset-4">
            {part}
          </mark>
        );
      })}
    </pre>
  );
});
