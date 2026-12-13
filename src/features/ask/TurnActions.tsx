import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { sourcesOf } from "../ai/found";

// What can be done with an answer: a reply drawn from it, and a copy.
export function TurnActions({ turn: { id, result, messageId } }: { turn: Turn }) {
  const s = useApp();
  const size = s.narrow ? 44 : 32;
  const text = result?.text.trim();
  if (!result || !text) return null;
  return (
    <div className="flex items-center gap-1">
      {(messageId !== null || sourcesOf(result).length > 0) && <Button size={size} iconStart="pencil" onClick={() => void s.draftFromAnswer(id)}>Draft reply from this</Button>}
      <IconButton icon="copy" size={size} label="Copy the answer" onClick={() => void navigator.clipboard.writeText(text).then(() => s.showToast("Copied"))} />
    </div>
  );
}
