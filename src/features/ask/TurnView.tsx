import type { Turn } from "../../state/assistant";
import { Text } from "../../ui/Text";
import { AnswerBody } from "../ai/AnswerBody";
import { isEmpty, leftOutLine } from "../ai/found";
import { TurnActions } from "./TurnActions";
import { TurnNotices } from "./TurnNotices";
import { TurnWork } from "./TurnWork";

// One question: how far it is, or the answer with what it rests on and what can be done with it.
export function TurnView({ turn }: { turn: Turn }) {
  const { result, busy } = turn;
  const left = result && leftOutLine(result);
  const line = left && <Text variant="small" tone="secondary" as="p">{left}</Text>;
  return (
    <section aria-label={turn.question} className="flex flex-col gap-3">
      <Text variant="heading" as="h3">{turn.question}</Text>
      {busy ? <TurnWork turn={turn} /> : (
        <>
          <TurnNotices turn={turn} />
          {result && !isEmpty(result) ? <AnswerBody result={result}>{line}</AnswerBody> : line}
          <TurnActions turn={turn} />
        </>
      )}
    </section>
  );
}
