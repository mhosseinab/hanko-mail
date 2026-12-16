import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import type { MessageDetail } from "../../types";

// In the Screener: someone writes for the first time. Allow lets them (and their waiting mail)
// into the inbox; Block sends their mail to Junk, as Block sender does.
export function ScreenerNotice({ m }: { m: MessageDetail }) {
  const s = useApp();
  if (s.folderId !== -12) return null;
  return (
    <Banner
      tone="info"
      icon="door-enter"
      title={`${m.fromName || m.fromAddress} writes to you for the first time`}
      text="Their mail waits here, without a notice, until you decide. Images and links stay off."
      action={{ label: "Allow", onClick: () => void s.allowSender(m.fromAddress) }}
      extra={<Button variant="subtle" iconStart="ban" onClick={() => void s.blockSender(m.id, false).then(() => s.loadScreened())}>Block</Button>}
    />
  );
}
