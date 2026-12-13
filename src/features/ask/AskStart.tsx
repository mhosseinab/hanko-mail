import { useApp } from "../../state";
import { PromptRow } from "../../ui/PromptRow";
import { Text } from "../../ui/Text";
import { messages } from "../ai/found";

const HERE = ["What do I need to do?", "Summarise the decisions", "What are the dates?"];
const ALL = ["What am I waiting for?", "What came in this week?", "Which invoices are due?"];

/** Before the first question: what can be asked about, and three to begin with. */
export function AskStart({ here, count }: { here: boolean; count: number }) {
  const ask = useApp((s) => s.askHanko);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <Text variant="heading" as="h3">{here ? "Ask about this conversation" : "Ask about your mail"}</Text>
        <Text tone="secondary" as="p">{!here ? "Hanko searches on this computer, then reads the best matches. Each answer has its source." : count === 1 ? "Answers come from its message, with the words they rest on." : `Answers come from its ${messages(count)}, each with its source.`}</Text>
      </div>
      <div className="flex flex-col gap-2">
        {(here ? HERE : ALL).map((q) => <PromptRow key={q} text={q} onClick={() => void ask(q)} />)}
      </div>
    </div>
  );
}
