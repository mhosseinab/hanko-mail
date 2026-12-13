import type { Turn } from "../../state/assistant";
import { isLocal } from "../../state/question";
import { useApp } from "../../state";
import { IconText } from "../../ui/IconText";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { AnswerBody } from "../ai/AnswerBody";
import { foundLine, isEmpty, unread } from "../ai/found";
import { ReadAll } from "./ReadAll";
import { TurnActions } from "./TurnActions";
import { TurnFilters } from "./TurnFilters";
import { TurnFound } from "./TurnFound";
import { TurnNotices } from "./TurnNotices";
import { TurnWork } from "./TurnWork";

// One question: what was searched, what to know about it, the answer with what it rests on, and
// what can be done with it.
export function TurnView({ turn }: { turn: Turn }) {
  const s = useApp();
  const { found, result, busy } = turn;
  const local = !result && !!turn.plan && isLocal(turn.plan);
  const held = found?.heldBack ? `${found.heldBack.toLocaleString("en-US")} held back` : "";
  // A count says it itself, and a conversation is all of its messages.
  const match = found && found.total > 0 && turn.messageId === null && !(local && turn.plan?.operation === "count") ? foundLine(found) : "";
  const line = result?.held ? "" : [match, held].filter(Boolean).join(" · ");
  const answered = !busy && result && !result.held && !isEmpty(result);
  return (
    <section aria-label={turn.question} className="flex flex-col gap-3">
      <Text variant="heading" as="h3">{turn.question}</Text>
      <TurnFilters turn={turn} />
      {line && <Text variant="small" tone="secondary" as="p">{line}</Text>}
      {busy ? <TurnWork turn={turn} /> : (
        <>
          {found?.meaningFailed && <IconText icon="info-circle" text={`Search by meaning was not available, so only words were searched: ${found.meaningFailed}.`} />}
          {!!found?.filesUnread && (
            <div className="flex flex-col items-start gap-1">
              <IconText icon="info-circle" text={unread(found.filesUnread)} />
              {s.settings.files_older !== "on" && <span className="pl-5"><TextButton link label="Files in older mail" onClick={() => s.setDialog("settings", "sync")} /></span>}
            </div>
          )}
          <TurnNotices turn={turn} />
          {answered && <AnswerBody result={result}><ReadAll turn={turn} /></AnswerBody>}
          {!answered && (!result || turn.readAll || turn.reading) && <ReadAll turn={turn} />}
          {local && found && !turn.failed && found.total > 0 && <TurnFound found={found} operation={turn.plan!.operation} />}
          <TurnActions turn={turn} />
        </>
      )}
    </section>
  );
}
