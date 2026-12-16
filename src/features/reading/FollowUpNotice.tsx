import { useEffect } from "react";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { InfoLine } from "../../ui/InfoLine";
import { Text } from "../../ui/Text";
import { longTime } from "../../lib/dates";
import { noReplyLine } from "../../lib/followUp";
import type { MessageDetail } from "../../types";

// A sent message's follow-up reminder, under its subject: "No reply yet from Lena since Tue 15 Dec."
// once it fired (frame 5b), a quiet line before then.
export function FollowUpNotice({ m }: { m: MessageDetail }) {
  const id = m.id;
  const s = useApp();
  useEffect(() => void useApp.getState().loadFollowUp(id), [id]);
  const f = s.followUp?.id === id ? s.followUp.value : null;
  if (!f) return null;
  const when = longTime(new Date(f.dueAt * 1000), new Date());
  if (!f.fired)
    return <InfoLine actions={<Button variant="subtle" onClick={() => void s.setFollowUp(id, null)}>Remove</Button>}><Text variant="small" tone="secondary">You will be reminded {when} if nobody replies.</Text></InfoLine>;
  return (
    <Banner
      single
      tone="warning"
      icon="mail-question"
      title={noReplyLine(m.to, m.date)}
      action={{ label: "Write a follow-up", icon: "message-reply", onClick: () => s.openReply(true) }}
      extra={<Button variant="subtle" iconStart="check" onClick={() => void s.setFollowUp(id, null)}>Done</Button>}
    />
  );
}
