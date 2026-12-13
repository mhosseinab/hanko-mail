import { useState } from "react";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import type { AiReadAll } from "../../types";
import { Button } from "../../ui/Button";
import { ConfirmCard } from "../../ui/ConfirmCard";
import { Icon, type IconName } from "../../ui/Icon";
import { MaskedText } from "../../ui/MaskedText";
import { ProgressBar } from "../../ui/ProgressBar";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { Well } from "../../ui/Well";
import { coverage, leftOut, messages } from "../ai/found";

// How much of the mail an answer rests on, and reading the rest of it: what would be sent, for the
// user to agree to, then how far it has come.
export function ReadAll({ turn }: { turn: Turn }) {
  const { narrow, prepareReadAll } = useApp();
  const r = turn.result;
  if (turn.readAll) return <Confirm turn={turn} all={turn.readAll} />;
  if (turn.reading) return <Reading {...turn.reading} again={!!r} />;
  const size = narrow ? 44 : 32;
  // Declined, or stopped before anything was read: nothing answers the question yet.
  if (!r && turn.found?.total && turn.plan?.operation === "extract" && !turn.failed && !turn.outdated)
    return <div className="flex"><Button size={size} onClick={() => void prepareReadAll(turn.id)}>Read every match</Button></div>;
  if (!r || !r.matching) return null;
  // With the filters changed, what was found is no longer what this answer is from.
  const rest = turn.outdated ? null : leftOut(r, turn.found);
  if (turn.messageId !== null && r.read >= r.matching && !rest)
    return <Text variant="small" tone="secondary" as="p">{r.read === 1 ? "Read the 1 message of this conversation" : `Read all ${messages(r.read)} of this conversation`}</Text>;
  // Once every message was read, the ones left out had nothing to read.
  const more = r.read < r.matching && !turn.readEvery && !turn.outdated && !r.incomplete;
  const said = (
    <div className="flex flex-col gap-0.5">
      <Text variant="small" tone={more ? "primary" : "secondary"} as="p">{coverage(r)}</Text>
      {rest && <Text variant="small" tone="secondary" as="p">{rest}</Text>}
    </div>
  );
  if (!more) return said;
  return (
    <Well tone="plain">
      {said}
      <Button size={size} onClick={() => void prepareReadAll(turn.id)}>{`Read all ${messages(r.matching)}`}</Button>
    </Well>
  );
}

function Confirm({ turn, all }: { turn: Turn; all: AiReadAll }) {
  const { narrow, confirmReadAll, cancelReadAll } = useApp();
  const [shown, setShown] = useState(false);
  const size = narrow ? 44 : 32;
  const n = all.ids.length;
  const lines: [IconName, string][] = [
    ["mail", `${messages(n)} ${n === 1 ? "goes" : "go"} to ${all.host}`],
    ["send", all.requests === 1 ? "In 1 request" : `In ${all.requests} requests, one after another`],
  ];
  if (all.requests > 1 && turn.plan?.operation !== "extract") lines.push(["sparkles", "A few more if a lot is found, to put the answer together"]);
  if (all.heldBack) lines.push(["shield-check", `${all.heldBack} held back: ${all.heldBack === 1 ? "it stays" : "they stay"} on this computer`]);
  if (all.withoutText) lines.push(["info-circle", `${all.withoutText} left out: ${all.withoutText === 1 ? "it has" : "they have"} no text on this computer`]);
  return (
    <ConfirmCard title={`Read ${messages(n)}?`}>
      <ul className="m-0 flex flex-col gap-1.5 p-0">
        {lines.map(([icon, text]) => (
          <li key={icon} className="flex items-start gap-2"><Icon name={icon} size={16} /><Text variant="small">{text}</Text></li>
        ))}
      </ul>
      <div className="flex"><TextButton link label={shown ? "Hide the exact text" : "See the exact text"} onClick={() => setShown(!shown)} /></div>
      {shown && (
        <Well tone="plain" height={260}>
          <Text variant="caption" tone="muted">THE INSTRUCTION</Text>
          <Text variant="small" as="p">{all.instruction}</Text>
          <Text variant="caption" tone="muted">THE MAIL</Text>
          <MaskedText text={all.text} hidden={all.hidden} label="The text to send" />
        </Well>
      )}
      <div className="flex gap-2">
        <Button variant="primary" size={size} disabled={n === 0} onClick={() => void confirmReadAll(turn.id)}>Read</Button>
        <Button size={size} onClick={() => cancelReadAll(turn.id)}>Cancel</Button>
      </div>
    </ConfirmCard>
  );
}

function Reading({ read, total, again }: { read: number; total: number; /** An earlier answer is shown meanwhile. */ again: boolean }) {
  const { narrow, stopHanko } = useApp();
  const label = `Reading ${read.toLocaleString("en-US")} of ${total.toLocaleString("en-US")}`;
  return (
    <Well tone="ai">
      <div className="flex flex-col gap-2.5 p-3">
        <div className="flex items-center justify-between gap-2">
          <Text variant="strong" as="h4">{label}</Text>
          <Button size={narrow ? 44 : 32} onClick={() => stopHanko()}>Stop</Button>
        </div>
        <ProgressBar label={label} value={read} max={total} />
        {again && <Text variant="small" tone="secondary" as="p">The first answer stays here until the new one is ready.</Text>}
      </div>
    </Well>
  );
}
