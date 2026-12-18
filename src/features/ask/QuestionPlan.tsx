import type { Turn } from "../../state/assistant";
import { Icon } from "../../ui/Icon";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";

const stages = [["discover", "Find"], ["read", "Read"], ["verify", "Check"], ["answer", "Answer"]] as const;

// Work can go back to an earlier stage when verification finds a gap.
export function QuestionPlan({ turn }: { turn: Turn }) {
  const step = turn.steps.at(-1);
  const phase = turn.live?.text ? "answer" : step?.phase ?? (step?.tool === "collect" || step?.tool === "open" ? "read" : "discover");
  return (
    <ol aria-label="Question plan" className="m-0 flex w-full flex-wrap items-center justify-between gap-1 p-0">
      {stages.map(([id, label], index) => (
        <li key={id} aria-current={id === phase ? "step" : undefined} className="flex items-center gap-1">
          {index > 0 && <Icon name="chevron-right" size={12} tone="muted" />}
          {id === phase ? <Tag tone="surface">{label}</Tag> : <Text variant="small" tone="secondary">{label}</Text>}
        </li>
      ))}
    </ol>
  );
}
