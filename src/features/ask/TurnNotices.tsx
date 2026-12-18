import { Notice } from "../../patterns/Notice";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { cutLine, isEmpty } from "../ai/found";

// What to know before reading an answer, or why there is none: one notice at a time.
export function TurnNotices({ turn }: { turn: Turn }) {
  const { narrow: touch, reask, keepGoing, resumeHanko } = useApp();
  const { result: r, failed } = turn;
  const again = { label: "Try again", onClick: () => void reask(turn.id) };
  const onward = { label: "Keep going", onClick: () => void keepGoing(turn.id) };
  if (failed && turn.checkpoint) {
    const reading = [...turn.steps].reverse().find(s => s.tool === "collect" && s.total > 0);
    const title = reading ? `Read ${reading.read.toLocaleString("en-US")} of ${reading.total.toLocaleString("en-US")} messages` : "Progress saved";
    const scope = turn.messageId === null ? "all allowed mail" : "the original conversation";
    return <Notice tone="warning" icon="alert-triangle" touch={touch} title={title}
      text={`${failed} You can resume with ${scope} in this session.${r ? " The earlier answer is below." : ""}`}
      action={{ label: "Resume", primary: true, onClick: () => void resumeHanko(turn.id) }}
      secondaryAction={{ ...again, label: "Start over" }} />;
  }
  if (failed)
    return <Notice tone="warning" icon="alert-triangle" touch={touch} title="Couldn’t reach your model" text={r ? `${failed} The earlier answer is below.` : `No answer this time: ${failed}`} action={again} />;
  if (r?.incomplete)
    return <Notice tone="warning" icon="alert-triangle" touch={touch} title="This answer may not be complete" text={[r.incomplete, cutLine(r)].filter(Boolean).join(" ")} action={r.cut ? onward : again} />;
  if (r?.cut)
    return <Notice icon="search" touch={touch} title="There may be more" text={cutLine(r)} action={onward} />;
  if (r && isEmpty(r)) return <Notice icon="search" title="No answer in these messages" text="Ask in another way." />;
  return null;
}
