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

// An Outbox message in the reading pane: why it has not left, its text, and Send now,
// Edit (back into the composer) and Delete in place of Reply.

const two = (n: number) => String(n).padStart(2, "0");
/** When it was last tried: the worker waits one minute per attempt so far, at most 30 (lib.rs, outbox_worker). */
const lastTry = (o: { sendAt: number; attempts: number }) => o.sendAt - 60 * Math.min(o.attempts, 30);
const clock = (t: number) => `${two(new Date(t * 1000).getHours())}:${two(new Date(t * 1000).getMinutes())}`;

export function OutboxPane() {
  const s = useApp();
  const now = useNow();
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
        {!o.filing && <><IconButton icon="trash" label="Delete" onClick={() => void s.deleteOutgoing(o.id)} />
        <IconButton icon="send" label="Send now" onClick={() => void s.sendNow(o.id)} /></>}
      </PaneToolbar>
      <Divider />
      <div className="min-h-0 flex-1">
        <Surface tone="surface" scroll label="Outbox message">
          <div className="flex flex-col gap-5 px-8 py-6">
            <ConversationHeader
              subject={o.subject || "(no subject)"}
              tags={[{ label: "Outbox", tone: "neutral" }, ...(account ? [{ label: account.name, tone: "brand" as const }] : [])]}
              count={o.filing ? "Sent" : st === "failed" ? "Not sent" : st === "waiting" ? "Waiting to send" : "Queued"}
            />
            {o.filing && <Banner tone="warning" title="Sent" text="Waiting to save a copy in Sent. Retrying won’t send this message again."
              action={{ label: "Retry saving", onClick: () => void s.sendNow(o.id) }} />}
            {st === "failed" && (
              <Banner
                tone="danger"
                title="This message wasn’t sent"
                text={`${o.lastError} Your message is kept here until it can be sent.`}
                action={signIn ? { label: "Reconnect", onClick: () => s.setDialog("settings", "accounts") } : { label: "Try again", onClick: () => void s.sendNow(o.id) }}
              />
            )}
            <SenderLine
              initials={initialsOf(account?.displayName ?? "")}
              name={account?.displayName ?? ""}
              detail={`to ${firstRecipient(o.to)}${account ? ` · ${account.name}` : ""}`}
              time={o.filing ? "Saving copy" : o.attempts > 0 ? `Tried ${clock(lastTry(o))}` : st === "waiting" ? `Sends ${clock(o.sendAt)}` : "Queued"}
              end={!o.filing && <IconButton icon="pencil" label="Edit" onClick={() => void s.editOutgoing(o.id)} />}
            />
            {copy ? <MailBody html={copy.html || "<p></p>"} plain="" images={false} /> : <Text tone="secondary">The text of this message is not kept on this computer.</Text>}
            {!o.filing && <div className="flex gap-2">
              <Button variant="primary" onClick={() => void s.sendNow(o.id)}>Send now</Button>
              <Button onClick={() => void s.editOutgoing(o.id)}>Edit</Button>
              <Button variant="subtle" onClick={() => void s.deleteOutgoing(o.id)}>Delete</Button>
            </div>}
          </div>
        </Surface>
      </div>
    </div>
  );
}
