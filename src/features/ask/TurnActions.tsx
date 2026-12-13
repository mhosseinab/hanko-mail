import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { isLocal } from "../../state/question";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { answerText, isEmpty, matches, sourcesOf } from "../ai/found";

// What can be done with an answer: a reply drawn from it, a copy, and its search in the list.
export function TurnActions({ turn }: { turn: Turn }) {
  const s = useApp();
  const { result: r, found, messageId } = turn;
  const answered = r && !r.held && !isEmpty(r) ? r : null;
  const size = s.narrow ? 44 : 32;
  const searchable = messageId === null && turn.plan !== null;
  const drafts = !!answered?.text.trim() && !answered.rows?.length && (messageId !== null || sourcesOf(answered).length > 0);
  const listed = !r && turn.plan && isLocal(turn.plan) && found?.total ? found : null;
  const text = answered ? answerText(answered) : !listed ? "" : turn.plan?.operation === "count" ? matches(listed.total) : listed.messages.map((m) => `${m.fromName || m.fromAddress}: ${m.subject || "(no subject)"}`).join("\n");
  const search = () => s.openAsSearch(turn.id);
  if (!searchable && !text) return null;
  return (
    <div className="flex items-center gap-1">
      {drafts && <Button size={size} iconStart="pencil" onClick={() => void s.draftFromAnswer(turn.id)}>Draft reply from this</Button>}
      {searchable && !drafts && <Button size={size} iconStart="search" onClick={search}>Open as search</Button>}
      {text && <IconButton icon="copy" size={size} label="Copy the answer" onClick={() => void navigator.clipboard.writeText(text).then(() => s.showToast("Copied"))} />}
      {searchable && drafts && <IconButton icon="search" size={size} label="Open as search" onClick={search} />}
    </div>
  );
}
