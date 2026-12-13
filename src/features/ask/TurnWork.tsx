import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { Button } from "../../ui/Button";
import { StepLine } from "../../ui/StepLine";
import { Text } from "../../ui/Text";
import { Well } from "../../ui/Well";
import { messages } from "../ai/found";

// A question on its way: what is being done, what is done, and Stop.

/** The steps to an answer. A question about the open conversation has nothing to plan. */
export function stepsOf(turn: Turn): { texts: string[]; now: number } {
  const here = turn.messageId !== null;
  const read = here ? (turn.found ? `Reading ${messages(turn.found.total)}` : "Reading its messages") : "Reading the best matches";
  const texts = here ? ["Opening this conversation", read] : ["Understanding the question", "Searching your mail", read];
  const order = here ? ["searching", "answering"] : ["planning", "searching", "answering"];
  return { texts, now: Math.max(0, order.indexOf(turn.step ?? "")) };
}

export function TurnWork({ turn }: { turn: Turn }) {
  const { narrow, stopHanko } = useApp();
  const { texts, now } = stepsOf(turn);
  return (
    <Well tone="ai">
      <div className="flex flex-col items-start gap-3 p-4">
        <Text variant="strong" as="h4">Reading your mail…</Text>
        <ul className="m-0 flex flex-col gap-2 p-0">
          {texts.map((t, i) => <StepLine key={i} state={i < now ? "done" : i === now ? "now" : "next"} text={t} />)}
        </ul>
        <Button size={narrow ? 44 : 32} onClick={() => stopHanko()}>Stop</Button>
      </div>
    </Well>
  );
}
