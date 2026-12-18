import { PaneToolbar } from "../../patterns/PaneToolbar";
import { kindView, useApp } from "../../state";
import { Avatar } from "../../ui/Avatar";
import { BriefRow } from "../../ui/BriefRow";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { MessageActions } from "../actions/MessageActions";
import { initialsOf } from "../mail-list/rows";
import { briefTime } from "../../lib/dates";
import type { MessageSummary } from "../../types";

// A sender group in the reading pane, its header selected (frames 7c, 7d): who, how many and how many
// unread; Mark all read, Archive all and, for a newsletter, Unsubscribe, which act on all of the
// sender's mail in the view; then each loaded message, newest first, which opens on a click.
// Nothing here marks mail read.

const messages = (n: number) => (n === 1 ? "1 message" : `${n} messages`);

export function SenderGroup({ mail }: { mail: MessageSummary[] }) {
  const s = useApp();
  const newest = mail[0];
  const row = mail.find((m) => m.id === s.messageId) ?? newest;
  const order = s.visibleMessages();
  const at = order.findIndex((m) => m.id === s.messageId);
  const unread = mail.filter((m) => m.unread).map((m) => m.id);
  const name = newest.fromName || newest.fromAddress;
  const key = s.senderGroup ?? newest.fromAddress.toLowerCase();
  const now = new Date();
  // In Newsletters or Notifications (frame 7) the view says the kind, and the line counts unread mail.
  const view = kindView(s);
  const count = view && unread.length ? `${unread.length} unread` : `${messages(mail.length)}${unread.length ? `, ${unread.length} unread` : ""}`;
  return (
    <div className="flex size-full flex-col">
      <PaneToolbar position={at >= 0 ? `${at + 1} of ${order.length}` : undefined} onPrevious={() => s.step(-1)} onNext={() => s.step(1)}>
        <MessageActions m={row} />
      </PaneToolbar>
      <Divider />
      <div className="min-h-0 flex-1">
        <Surface key={newest.fromAddress} tone="surface" scroll focusable label={`Mail from ${name}`}>
          <div className="flex flex-col px-8 pb-6 pt-[26px]">
            <div className="flex items-start gap-3">
              <div className="mt-0.5 flex">
                <Avatar initials={initialsOf(name)} size={40} />
              </div>
              <div className="flex min-w-0 flex-col gap-0.5">
                <Text variant="subject" as="h2" truncate>{name}</Text>
                <Text variant="small" tone="secondary" truncate>{`${newest.fromAddress} · ${count}`}</Text>
              </div>
            </div>
            <div className="mt-[18px] flex flex-wrap gap-2">
              <Button size={38} iconStart="check" disabled={!unread.length} onClick={() => void s.groupAsking(key, "read")}>Mark all read</Button>
              <Button size={38} iconStart="archive" onClick={() => void s.groupAsking(key, "archive")}>Archive all</Button>
              {(s.kinds[newest.id] ?? view) === "newsletter" && <Button size={38} onClick={() => void s.unsubscribe(newest)}>Unsubscribe</Button>}
            </div>
            <div className="mt-[18px] flex flex-col">
              <Divider />
              {mail.map((m) => (
                <BriefRow key={m.id} subject={m.subject || "(no subject)"} snippet={m.preview} time={briefTime(new Date(m.date * 1000), now)} unread={m.unread} onClick={() => void s.selectMessage(m.id, "message")} />
              ))}
            </div>
          </div>
        </Surface>
      </div>
    </div>
  );
}
