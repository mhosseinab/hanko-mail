import { QuestionPlan } from "./QuestionPlan";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { ProgressBar } from "../../ui/ProgressBar";
import { Text } from "../../ui/Text";
import { Well } from "../../ui/Well";

export function PausedWork({ turn }: { turn: Turn }) {
  const { narrow, chat, resumeHanko, reask, discardHanko } = useApp();
  const reading = [...turn.steps].reverse().find(s => s.tool === "collect" && s.total > 0);
  const title = reading ? `Read ${reading.read.toLocaleString("en-US")} of ${reading.total.toLocaleString("en-US")} messages` : "Progress saved";
  const scope = turn.messageId === null ? "all allowed mail" : "the original conversation";
  const size = narrow ? 44 : 32;
  const busy = chat.some(t => t.busy);
  return (
    <Well tone="plain">
      <div className="flex w-full items-center justify-between gap-2">
        <Text variant="strong" as="h4">{title}</Text>
        <IconButton icon="trash" label="Discard saved progress" size={size} onClick={() => void discardHanko(turn.id)} />
      </div>
      <QuestionPlan turn={turn} />
      {reading && <ProgressBar label="Messages read" value={reading.read} max={reading.total} />}
      <Text variant="small" tone="secondary" as="p">
        {turn.failed ? `${turn.failed} ` : "Paused when HankoMail closed. "}
        Resume with {scope}.{turn.result && " The earlier answer is below."}
      </Text>
      <div className="flex flex-wrap gap-1 pt-1">
        <Button size={size} variant="primary" disabled={busy} onClick={() => void resumeHanko(turn.id)}>Resume</Button>
        <Button size={size} variant="subtle" disabled={busy} onClick={() => void reask(turn.id)}>Start over</Button>
      </div>
    </Well>
  );
}
