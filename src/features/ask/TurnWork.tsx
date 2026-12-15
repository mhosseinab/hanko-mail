import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import type { AiStep } from "../../types";
import { Button } from "../../ui/Button";
import { StepLine } from "../../ui/StepLine";
import { Text } from "../../ui/Text";
import { Well } from "../../ui/Well";

// A question on its way: what was looked up, what is being done now, and Stop.

const withWords = (text: string, about: string) => (about ? `${text}: ${about}` : text);
const SAID: Record<AiStep["tool"], (s: AiStep) => string> = {
  sql: (s) => withWords("Searching your mail", s.about),
  open: (s) => `Opening ${s.about}`,
  remote_search: (s) => withWords("Searching on the mail server", s.about),
  collect: (s) => `Reading ${s.read.toLocaleString("en-US")} of ${s.total.toLocaleString("en-US")} messages`,
};

/** What is being done now. Between two steps the model reads what the last one found. */
export function nowText({ steps }: Turn): string {
  const step = steps.find((s) => !s.done);
  return step ? SAID[step.tool](step) : steps.length ? "Reading what was found" : "Understanding the question";
}

export function TurnWork({ turn }: { turn: Turn }) {
  const { narrow, stopHanko } = useApp();
  return (
    <Well tone="ai">
      <div className="flex flex-col items-start gap-3 p-4">
        <Text variant="strong" as="h4">Reading your mail…</Text>
        <ul className="m-0 flex flex-col gap-2 p-0">
          {turn.steps.filter((s) => s.done).map((s) => <StepLine key={s.n} state="done" text={SAID[s.tool](s)} />)}
          <StepLine state="now" text={nowText(turn)} />
        </ul>
        <Button size={narrow ? 44 : 32} onClick={() => stopHanko()}>Stop</Button>
      </div>
    </Well>
  );
}
