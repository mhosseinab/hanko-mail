import { useEffect } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { SuggestionCard } from "../../ui/SuggestionCard";
import { suggestionParagraphs } from "../../lib/suggestion";
import type { MessageDetail } from "../../types";

// Auto-Drafts: the reply the engine suggested for new mail, when Settings, AI & privacy asks for
// one. It was written in the background; this only reads it.
export function SuggestedReply({ m }: { m: MessageDetail }) {
  const s = useApp();
  useEffect(() => void useApp.getState().loadSuggestion(m.id), [m.id]);
  const sug = s.suggestions[m.id];
  if (!sug) return null;
  return (
    <SuggestionCard
      note={`By your model at ${s.aiStatus?.host || "your server"} · names masked`}
      text={suggestionParagraphs(sug.html).join("\n\n")}
      actions={
        <>
          <Button variant="primary" iconStart="check" onClick={() => s.useSuggestion(m.id)}>Use this reply</Button>
          <Button variant="subtle" iconStart="pencil" onClick={() => s.useSuggestion(m.id, true)}>Edit</Button>
          <Button variant="subtle" iconStart="x" onClick={() => void s.discardSuggestion(m.id)}>Discard</Button>
        </>
      }
    />
  );
}
