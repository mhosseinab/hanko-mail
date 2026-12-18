import { useEffect, useState } from "react";
import { QuestionPlan } from "./QuestionPlan";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import type { AiStep } from "../../types";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { ProgressBar } from "../../ui/ProgressBar";
import { StepLine } from "../../ui/StepLine";
import { Text } from "../../ui/Text";
import { Well } from "../../ui/Well";

// A question on its way: what was looked up, what is being done now, and Stop.

const withWords = (text: string, about: string) => (about ? `${text}: ${about}` : text);
const SAID: Record<AiStep["tool"], (s: AiStep) => string> = {
  sql: (s) => withWords("Searching your mail", s.about),
  open: (s) => s.about ? `Opening ${s.about}` : "Opening a message",
  remote_search: (s) => withWords("Searching on the mail server", s.about),
  collect: (s) => s.total ? `Reading ${s.read.toLocaleString("en-US")} of ${s.total.toLocaleString("en-US")} messages` : "Finding matching messages",
  skill: () => "Looking up how best to answer",
};

/** A step that is done, with what it found where it says. */
const doneText = (s: AiStep) => (s.found ? `${SAID[s.tool](s)}, found ${s.found.toLowerCase()}` : SAID[s.tool](s));

/** What is being done now. Between two steps the model reads what the last one found, or writes. */
export function nowText({ steps, live }: Turn): string {
  const step = steps.find((s) => !s.done);
  if (step) return [SAID[step.tool](step), step.status].filter(Boolean).join(". ");
  if (live?.text) return "Writing the answer";
  const last = steps.at(-1);
  if (last?.status) return last.status;
  return steps.length ? "Reading what was found" : "Understanding the question";
}

/** The end of a long thought: the part being thought now. */
const lastOf = (text: string, size = 300) => (text.length > size ? `…${text.slice(-size).trimStart()}` : text);

// Keep the clock local to this label. The mail UI need not render every second.
function Elapsed({ startedAt }: { startedAt: number }) {
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const seconds = Math.max(0, Math.floor((now - startedAt) / 1000));
  const value = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
  return <span className="flex items-center gap-1">
    <Icon name="clock" size={14} />
    <Text variant="small" tone="secondary">{value}</Text>
  </span>;
}

function Reading({ step }: { step: AiStep }) {
  const progress = Math.floor(100 * step.read / step.total);
  return (
    <div className="flex w-full flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <Text>{step.read.toLocaleString("en-US")} of {step.total.toLocaleString("en-US")} messages</Text>
        <Text variant="strong" tone="brand">{progress}%</Text>
      </div>
      <ProgressBar label="Messages read" value={step.read} max={step.total} smooth />
      {!!step.saved && <div className="flex items-center gap-1">
        <Icon name="lock" size={14} />
        <Text variant="small" tone="secondary">Saved through message {step.saved.toLocaleString("en-US")}</Text>
      </div>}
    </div>
  );
}

export function TurnWork({ turn }: { turn: Turn }) {
  const { narrow, stopHanko, toggleAsk, messageId } = useApp();
  const active = turn.steps.find(s => !s.done);
  const reading = active?.tool === "collect" && active.total > 0;
  const scope = turn.messageId === null ? "All allowed mail" : turn.messageId === messageId ? "This conversation" : "Original conversation";
  const size = narrow ? 44 : 32;
  return (
    <Well tone="ai">
      <div className="flex flex-col items-start gap-3 p-4">
        <div className="flex w-full items-center justify-between gap-2">
          <Text variant="strong" as="h4">{turn.steps.length ? scope : "Reading your mail…"}</Text>
          {turn.startedAt !== undefined && <Elapsed startedAt={turn.startedAt} />}
        </div>
        <QuestionPlan turn={turn} />
        <ul className="m-0 flex flex-col gap-2 p-0">
          {turn.steps.filter((s) => s.done).slice(-2).map((s) => <StepLine key={s.n} state="done" text={doneText(s)} />)}
          <StepLine state="now" text={reading ? active.status || (active.read === active.total ? "Checking results" : "Reading your mail…") : nowText(turn)} />
        </ul>
        {reading && <Reading step={active} />}
        {turn.live?.thought && <Text variant="small" tone="muted">{lastOf(turn.live.thought)}</Text>}
        {turn.live?.text && <Text variant="body" as="p">{turn.live.text}</Text>}
        <div className="flex flex-wrap gap-1">
          <Button size={size} onClick={toggleAsk}>Run in background</Button>
          <Button size={size} variant="subtle" onClick={stopHanko}>Stop</Button>
        </div>
      </div>
    </Well>
  );
}
