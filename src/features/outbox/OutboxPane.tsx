import { ConversationHeader } from "../../patterns/ConversationHeader";
import { PaneToolbar } from "../../patterns/PaneToolbar";
import { SenderLine } from "../../patterns/SenderLine";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { IconButton } from "../../ui/IconButton";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { initialsOf } from "../mail-list/rows";
import { MailBody } from "../reading/MailBody";
import { firstRecipient, stateOf } from "./status";
import { useNow } from "./useNow";

// An Outbox message in the reading pane (plan D26): why it has not left, its text, and Send now,
// Edit (back into the composer) and Delete in place of Reply.

const N = { tag: "41:3562", state: "41:3566", time: "41:3584", banner: "41:3761", actions: "41:3593", send: "42:3888", edit: "42:3896", remove: "41:3596" };
const two = (n: number) => String(n).padStart(2, "0");
/** When it was last tried: the worker waits one minute per attempt so far, at most 30 (lib.rs, outbox_worker). */
const lastTry = (o: { sendAt: number; attempts: number }) => o.sendAt - 60 * Math.min(o.attempts, 30);
const clock = (t: number) => `${two(new Date(t * 1000).getHours())}:${two(new Date(t * 1000).getMinutes())}`;

export function OutboxPane({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const now = useNow();
  const n = nodes ? N : undefined;
  const order = [...s.outbox].sort((a, b) => Number(!!b.lastError) - Number(!!a.lastError) || a.sendAt - b.sendAt);
  const at = order.findIndex((o) => o.id === s.outboxOpen);
  const o = order[at];
  if (!o) return null;
  const copy = s.sending.find((d) => d.outboxId === o.id);
  const account = s.accounts.find((a) => a.id === o.accountId);
  const st = stateOf(o, now);
  const signIn = /sign in/i.test(o.lastError ?? "");
  const step = (by: number) => order[at + by] && s.openOutbox(order[at + by].id);
  return (
    <div className="flex size-full flex-col">
      <PaneToolbar position={`${at + 1} of ${order.length}`} onPrevious={() => step(-1)} onNext={() => step(1)}>
        <IconButton icon="trash" label="Delete" onClick={() => void s.deleteOutgoing(o.id)} />
        <IconButton icon="send" label="Send now" onClick={() => void s.sendNow(o.id)} />
      </PaneToolbar>
      <Divider />
      <div className="min-h-0 flex-1">
        <Surface tone="surface" scroll label="Outbox message">
          <div className="flex flex-col gap-5 px-8 py-6">
            <ConversationHeader
              subject={o.subject || "(no subject)"}
              tags={[{ label: "Outbox", tone: "neutral" }, ...(account ? [{ label: account.displayName, tone: "brand" as const }] : [])]}
              count={st === "failed" ? "Not sent" : st === "waiting" ? "Waiting to send" : "Queued"}
              parts={{ firstTag: n?.tag, count: n?.state }}
            />
            {st === "failed" && (
              <Banner
                tone="danger"
                title="This message wasn’t sent"
                text={`${o.lastError} Your message is kept here until it can be sent.`}
                action={signIn ? { label: "Reconnect", onClick: () => s.setDialog("settings", "accounts") } : { label: "Try again", onClick: () => void s.sendNow(o.id) }}
                node={n?.banner}
              />
            )}
            <SenderLine
              initials={initialsOf(account?.displayName ?? "")}
              name={account?.displayName ?? ""}
              detail={`to ${firstRecipient(o.to)}${account ? ` · ${account.displayName}` : ""}`}
              time={o.attempts > 0 ? `Tried ${clock(lastTry(o))}` : st === "waiting" ? `Sends ${clock(o.sendAt)}` : "Queued"}
              end={<IconButton icon="pencil" label="Edit" onClick={() => void s.editOutgoing(o.id)} />}
              timeNode={n?.time}
            />
            {copy ? <MailBody html={copy.html || "<p></p>"} plain="" images={false} /> : <Text tone="secondary">The text of this message is not kept on this computer.</Text>}
            <div data-node={n?.actions} className="flex gap-2">
              <Button variant="primary" onClick={() => void s.sendNow(o.id)} node={n?.send}>Send now</Button>
              <Button onClick={() => void s.editOutgoing(o.id)} node={n?.edit}>Edit</Button>
              <Button variant="subtle" onClick={() => void s.deleteOutgoing(o.id)} node={n?.remove}>Delete</Button>
            </div>
          </div>
        </Surface>
      </div>
    </div>
  );
}
