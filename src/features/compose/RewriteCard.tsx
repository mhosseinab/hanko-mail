import { AiSurface } from "../../patterns/AiSurface";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";
import { AiWarning } from "../ai/AiWarning";

// The suggested rewrite: beside the original, which stays until the
// suggestion is applied. Use draft, Try again, Discard; Stop while it runs; AI unavailable keeps the draft.

export function RewriteCard({ onUse }: { onUse: (text: string) => void }) {
  const s = useApp();
  const r = s.rewrite;
  if (r.state === "none") return null;
  const again = () => void s.startRewrite(r.instruction, r.preset);
  if (r.state === "running")
    return (
      <AiSurface icon="wand" title={r.looking ? "Looking through your mail…" : "Rewriting your draft…"} radius={12} action={{ label: "Stop", onClick: s.stopRewrite }}>
        <Text tone="secondary">Your draft stays as it is while this runs.</Text>
      </AiSurface>
    );
  if (r.state === "failed" && r.warned !== undefined)
    return <AiWarning icon="wand" messageId={r.warned} onAllowed={again} onDiscard={s.discardRewrite} />;
  if (r.state === "failed")
    return (
      <AiSurface icon="wand" title="AI unavailable" radius={12}>
        <Text tone="secondary">{`No rewrite this time: ${r.reason} Your draft is unchanged.`}</Text>
        <div className="flex gap-2 pt-2">
          <Button size={36} onClick={again}>Try again</Button>
          <Button variant="subtle" size={36} onClick={s.discardRewrite}>Discard</Button>
        </div>
      </AiSurface>
    );
  return (
    <AiSurface icon="wand" title="Suggested rewrite" radius={12} roomy="rewrite" trailing={<Tag tone="surface">{r.preset}</Tag>}>
      <div className="flex flex-col gap-6">
        {r.text.split(/\n{2,}/).map((p, i) => (
          <div key={i} className="flex flex-col">
            {p.split("\n").map((line, j) => (
              <Text key={j} variant="body">{line}</Text>
            ))}
          </div>
        ))}
      </div>
      <div className="flex items-center gap-2">
        <Button variant="primary" size={36} onClick={() => onUse(r.text)}>Use draft</Button>
        <Button variant="subtle" size={36} onClick={again}>Try again</Button>
        <Button variant="subtle" size={36} onClick={s.discardRewrite}>Discard</Button>
        <span className="flex-1" />
        <Text variant="small" tone="secondary">Your original stays until you apply this.</Text>
      </div>
    </AiSurface>
  );
}
