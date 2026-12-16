import type { ReactNode } from "react";
import { Icon } from "./Icon";

// A suggested reply waiting on a message, in the AI tone like the conversation summary, so AI
// output always looks like AI output: the pen-on-a-line icon, a title, a note, the text, actions.
export function SuggestionCard({ note, text, writing, actions }: { note: string; text: string; writing?: boolean; actions?: ReactNode }) {
  return (
    <section aria-label="Suggested reply" className="flex flex-col gap-3 rounded-[10px] bg-ai px-4 py-3.5">
      <div className="flex items-center gap-2">
        <Icon name="writing" size={18} tone="ai" />
        <span className="flex-1 text-label text-ai-ink">{writing ? "Writing a suggested reply…" : "Suggested reply"}</span>
        <span className="text-small text-muted">{note}</span>
      </div>
      {!writing && <div className="flex flex-col gap-2 whitespace-pre-line text-body text-primary">{text.split(/\n{2,}/).map((p, i) => <p key={i} className="m-0">{p}</p>)}</div>}
      {!writing && actions && <div className="flex gap-2">{actions}</div>}
    </section>
  );
}
