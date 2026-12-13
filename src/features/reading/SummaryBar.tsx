import { useState } from "react";
import { Button } from "../../ui/Button";
import { AiSurface } from "../../patterns/AiSurface";
import { useApp } from "../../state";
import { CitedText } from "../../ui/CitedText";
import { IconButton } from "../../ui/IconButton";
import { Text } from "../../ui/Text";
import { AiWarning } from "../ai/AiWarning";
import { shape } from "../ai/answer";

// The conversation summary over the message: Summarize,
// then Stop while it runs, the summary with its citations, or why there is none.

export function SummaryBar({ messageId, warned, narrow, chip }: {
  messageId: number;
  warned: boolean;
  /** One full-width button before a summary. */
  narrow?: boolean;
  /** Nothing before a summary: the sender line's SummarizeButton asks for one. */
  chip?: boolean;
}) {
  const s = useApp();
  const st = s.summaries[messageId];
  const [folded, setFolded] = useState(false);
  const consent = s.settings.ai_consent === "yes";
  // Before a summary the wide pane offers it as a button on the sender line (SummarizeButton).
  if (chip && (!consent || !st)) return null;
  if (!consent)
    return <AiSurface icon="sparkles" title="AI off" action={{ label: "Set up AI", onClick: () => s.setDialog("settings", "ai") }} />;
  if (!st && narrow)
    return <Button variant="ai" size={44} wide iconStart="sparkles" onClick={() => void s.summarize(messageId, warned)}>Summarize conversation</Button>;
  if (!st) return <AiSurface icon="sparkles" title="Catch up on this conversation" action={{ label: "Summarize", onClick: () => void s.summarize(messageId, warned) }} />;
  if (st.busy)
    return (
      <AiSurface icon="sparkles" title="Summarizing this conversation…" action={{ label: "Stop", onClick: () => s.stopSummary(messageId) }}>
        <Text tone="secondary">Reading the messages that may be sent to the AI.</Text>
      </AiSurface>
    );
  if (st.failed)
    return (
      <AiSurface icon="sparkles" title="AI unavailable" action={{ label: "Try again", onClick: () => void s.summarize(messageId, warned) }}>
        <Text tone="secondary">{`No summary this time: ${st.failed} Your mail is unchanged.`}</Text>
      </AiSurface>
    );
  const r = st.result!;
  if (r.canAllow)
    return <AiWarning icon="sparkles" messageId={messageId} onAllowed={() => void s.summarize(messageId, warned)} />;
  if (r.held)
    return (
      <AiSurface icon="sparkles" title="No summary">
        <Text tone="secondary">{r.held}</Text>
      </AiSurface>
    );
  const open = (n: number) => {
    const src = r.sources[n - 1];
    if (src) void s.selectMessage(src.id);
  };
  const { paragraphs } = shape(r.text, true);
  return (
    <AiSurface
      icon="sparkles"
      title="Conversation summary"
      trailing={<IconButton icon="chevron-down" size={24} label={folded ? "Show the summary" : "Hide the summary"} pressed={!folded} onClick={() => setFolded(!folded)} />}
    >
      {!folded && (
        <div className="flex flex-col">
          {paragraphs.map((p, i) => (
            <CitedText key={i} parts={p} variant="ui" onCite={open} />
          ))}
        </div>
      )}
    </AiSurface>
  );
}

/** Summarize as one sparkle button, for the sender line; Set up AI while AI is off. */
export function SummarizeButton({ messageId, warned }: { messageId: number; warned: boolean }) {
  const s = useApp();
  if (s.summaries[messageId]) return null;
  return s.settings.ai_consent === "yes" ? (
    <IconButton icon="sparkles" label="Summarize this conversation" onClick={() => void s.summarize(messageId, warned)} />
  ) : (
    <IconButton icon="sparkles" label="Set up AI to summarize" onClick={() => s.setDialog("settings", "ai")} />
  );
}
