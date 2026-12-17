import { direction } from "../../lib/languages";
import { AiSurface } from "../../patterns/AiSurface";
import { useApp } from "../../state";
import { Text } from "../../ui/Text";
import { AiWarning } from "../ai/AiWarning";

// A translation over the message: Stop while it runs, then "Translated into German" with
// Show original, or why there is none. Nothing before the user asks (TranslateButton does).

export function TranslateBar({ messageId, warned }: { messageId: number; warned: boolean }) {
  const s = useApp();
  const t = s.translations[messageId];
  if (!t || s.settings.ai_consent !== "yes") return null;
  const again = () => void s.translate(messageId, warned, t.to);
  if (t.busy)
    return (
      <AiSurface icon="world" title={`Translating into ${t.to}…`} action={{ label: "Stop", onClick: () => s.stopTranslation(messageId) }}>
        <Text tone="secondary">Reading the message that may be sent to the AI.</Text>
      </AiSurface>
    );
  if (t.failed)
    return (
      <AiSurface icon="world" title="AI unavailable" action={{ label: "Try again", onClick: again }}>
        <Text tone="secondary">{`No translation this time: ${t.failed} Your mail is unchanged.`}</Text>
      </AiSurface>
    );
  const r = t.result!;
  if (r.canAllow) return <AiWarning icon="world" messageId={messageId} onAllowed={again} />;
  if (r.held)
    return (
      <AiSurface icon="world" title="No translation">
        <Text tone="secondary">{r.held}</Text>
      </AiSurface>
    );
  return (
    <AiSurface
      icon="world"
      title={`Translated into ${t.to}`}
      action={t.original ? { label: "Show translation", onClick: () => s.showOriginal(messageId, false) } : { label: "Show original", onClick: () => s.showOriginal(messageId, true) }}
    >
      {r.incomplete && <Text tone="secondary">{r.incomplete}</Text>}
    </AiSurface>
  );
}

/** The translation to show in place of the message's own text, while it is shown: in HTML when it kept the message's formatting, and which way its language reads. */
export function useTranslated(messageId: number): { text: string; html: string | null; dir: "rtl" | "ltr" } | undefined {
  const t = useApp((s) => s.translations[messageId]);
  const r = t?.result;
  return r && !t.original && !r.held && !r.canAllow ? { text: r.text, html: r.html, dir: direction(t.to) } : undefined;
}
