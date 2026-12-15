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
  skill: () => "Looking up how best to answer",
};

/** A step that is done, with what it found where it says. */
const doneText = (s: AiStep) => (s.found ? `${SAID[s.tool](s)}, found ${s.found.toLowerCase()}` : SAID[s.tool](s));

/** What is being done now. Between two steps the model reads what the last one found, or writes. */
export function nowText({ steps, live }: Turn): string {
  const step = steps.find((s) => !s.done);
  if (step) return SAID[step.tool](step);
  if (live?.text) return "Writing the answer";
  return steps.length ? "Reading what was found" : "Understanding the question";
}

/** The end of a long thought: the part being thought now. */
const lastOf = (text: string, size = 300) => (text.length > size ? `…${text.slice(-size).trimStart()}` : text);

export function TurnWork({ turn }: { turn: Turn }) {
  const { narrow, stopHanko } = useApp();
  return (
    <Well tone="ai">
      <div className="flex flex-col items-start gap-3 p-4">
        <Text variant="strong" as="h4">Reading your mail…</Text>
        <ul className="m-0 flex flex-col gap-2 p-0">
          {turn.steps.filter((s) => s.done).map((s) => <StepLine key={s.n} state="done" text={doneText(s)} />)}
          <StepLine state="now" text={nowText(turn)} />
        </ul>
        {turn.live?.thought && <Text variant="small" tone="muted">{lastOf(turn.live.thought)}</Text>}
        {turn.live?.text && <Text variant="body" as="p">{turn.live.text}</Text>}
        <Button size={narrow ? 44 : 32} onClick={() => stopHanko()}>Stop</Button>
      </div>
    </Well>
  );
}
