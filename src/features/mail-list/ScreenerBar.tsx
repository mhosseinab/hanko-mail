import { useApp } from "../../state";
import { InfoLine } from "../../ui/InfoLine";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";

// Above an inbox list: people who wrote for the first time wait in the Screener.
export function ScreenerBar() {
  const s = useApp();
  if (s.screenedCount === 0 || s.folderId === -12) return null;
  const n = s.screenedCount;
  return (
    <div className="px-3 pt-2">
      <InfoLine actions={<Button variant="subtle" onClick={() => s.selectFolder(-12)}>Review</Button>}>
        <Text variant="small" tone="secondary">{n === 1 ? "1 new sender is waiting" : `${n} new senders are waiting`}</Text>
      </InfoLine>
    </div>
  );
}
