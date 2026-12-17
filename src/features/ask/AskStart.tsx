import { useApp } from "../../state";
import { PromptRow } from "../../ui/PromptRow";
import { Text } from "../../ui/Text";
import { messages } from "../ai/found";

const HERE = ["What do I need to do?", "Summarise the decisions", "What are the dates?"];
const ALL = ["What am I waiting for?", "What came in this week?", "Which invoices are due?"];

function scopeText(here: boolean, count: number) {
  if (!here) return "Hanko looks through your mail until it finds the answer, and names its sources.";
  if (!count) return "Answers come from this conversation only.";
  if (count === 1) return "Answers come from its message, with the message they rest on.";
  return `Answers come from its ${messages(count)}, each with its source.`;
}

/** Before the first question: what can be asked about, and three to begin with. */
export function AskStart({ here, count }: { here: boolean; count: number }) {
  const ask = useApp((s) => s.askHanko);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <Text variant="heading" as="h3">{here ? "Ask about this conversation" : "Ask about your mail"}</Text>
        <Text tone="secondary" as="p">{scopeText(here, count)}</Text>
      </div>
      <div className="flex flex-col gap-2">
        {(here ? HERE : ALL).map((q) => <PromptRow key={q} text={q} onClick={() => void ask(q)} />)}
      </div>
    </div>
  );
}
