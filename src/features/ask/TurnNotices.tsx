import { Notice } from "../../patterns/Notice";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { dropped, isEmpty, unsearched } from "../ai/found";

// What to know before reading an answer, or why there is none: one notice at a time.
export function TurnNotices({ turn }: { turn: Turn }) {
  const { narrow: touch, reask, prepareReadAll, setDialog } = useApp();
  const { result: r, found, failed, outdated } = turn;
  const tried = found ? [dropped(found), unsearched(found.withoutText)].filter(Boolean).join(" ") : "";
  if (failed)
    return (
      <Notice tone="warning" icon="alert-triangle" touch={touch} title="Couldn’t reach your model" text={r ? `${failed} The earlier answer is below.` : `No answer this time: ${failed}`}
        action={{ label: "Try again", onClick: () => void (r && !outdated ? prepareReadAll(turn.id) : reask(turn.id)) }} />
    );
  if (outdated)
    return (
      <Notice icon="filter" touch={touch} title="The filters changed" text={r ? "The answer below is for the earlier filters." : "Ask again for an answer with these filters."}
        action={{ label: "Ask again", primary: true, onClick: () => void reask(turn.id) }} />
    );
  if (r?.incomplete) {
    const stopped = r.incomplete === "Stopped.";
    return (
      <Notice tone="warning" icon="alert-triangle" touch={touch} title={`${stopped ? "Stopped" : "Reading ended"} after ${r.read} of ${r.matching} messages`}
        text={`${stopped ? "" : `${r.incomplete} `}What was read so far is below.`} action={{ label: "Try again", onClick: () => void prepareReadAll(turn.id) }} />
    );
  }
  if (found && found.total === 0 && (!r || r.held))
    return <Notice icon="search" title="No messages match" text={[tried, "Change the words, or ask in another way."].filter(Boolean).join(" ")} />;
  if (r?.held)
    return (
      <Notice icon="shield-check" touch={touch} title={found?.total === 1 ? "This message stays on this computer" : "These messages stay on this computer"} text={r.held}
        action={{ label: "Privacy settings", onClick: () => setDialog("settings", "ai") }} />
    );
  if (r && isEmpty(r)) return <Notice icon="search" title="No answer in these messages" text={["Ask in another way, or change the filters.", tried].filter(Boolean).join(" ")} />;
  if (tried) return <Notice icon="info-circle" title="About this search" text={tried} />;
  return null;
}
