import { useEffect } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { SuggestionCard } from "../../ui/SuggestionCard";
import type { MessageDetail } from "../../types";

// Auto-Drafts: the suggested reply under a message from a person, when Settings, AI & privacy
// asks for one (state/suggestions.ts decides when).
export function SuggestedReply({ m }: { m: MessageDetail }) {
  const s = useApp();
  useEffect(() => void useApp.getState().suggestReply(m), [m.id]);
  const sug = s.suggestions[m.id];
  if (!sug || sug.state === "none") return null;
  return (
    <SuggestionCard
      writing={sug.state === "writing"}
      note={`By your model at ${s.aiStatus?.host || "your server"} · names masked`}
      text={sug.state === "ready" ? sug.text : ""}
      actions={
        <>
          <Button variant="primary" iconStart="check" onClick={() => s.useSuggestion(m.id)}>Use this reply</Button>
          <Button variant="subtle" iconStart="x" onClick={() => s.discardSuggestion(m.id)}>Discard</Button>
        </>
      }
    />
  );
}
