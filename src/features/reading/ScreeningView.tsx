import { longTime } from "../../lib/dates";
import { PersonHeader } from "../../patterns/PersonHeader";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { Text } from "../../ui/Text";
import type { MessageDetail } from "../../types";
import { initialsOf } from "../mail-list/rows";
import { MailBody } from "./MailBody";
import { SenderWarning } from "./Notices";
import type { Warnings } from "./warnings";

// In the Screener (frame 9a): someone writes for the first time. Allow lets them (and their waiting
// mail) into the inbox; Block sends their mail to Junk, as Block sender does; Decide later leaves it
// waiting. No reply buttons, and images and links stay off, until the sender is allowed; a sender that
// may be forged is warned about as in the reading pane.
export function ScreeningView({ m, w }: { m: MessageDetail; w: Warnings }) {
  const s = useApp();
  const name = m.fromName || m.fromAddress;
  const detail = [m.fromAddress, `first message ${longTime(new Date(m.date * 1000), new Date())}`, ...(w.confirmed && w.reasons.length === 0 ? ["sender checks passed"] : [])].join(" · ");
  return (
    <div className="flex flex-col gap-5">
      <PersonHeader
        initials={initialsOf(name)}
        title={`${name} writes to you for the first time`}
        detail={detail}
        actions={
          <>
            <Button variant="primary" iconStart="user-check" onClick={() => void s.allowSender(m.fromAddress)}>Allow</Button>
            <Button variant="danger" iconStart="ban" onClick={() => void s.blockSender(m.id, false).then(() => s.loadScreened())}>Block</Button>
            <Button iconStart="eye-off" onClick={() => s.closeMessage()}>Decide later</Button>
          </>
        }
      />
      <SenderWarning m={m} reasons={w.reasons} />
      <Divider />
      <div className="flex flex-col gap-2">
        <Text variant="heading" as="h3">{m.subject || "(no subject)"}</Text>
        <MailBody html={w.html} plain={m.plain} images={false} links={false} />
      </div>
      <Text variant="small" tone="muted">Images and links stay off until you allow this sender.</Text>
    </div>
  );
}
