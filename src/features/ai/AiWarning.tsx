import { AiSurface } from "../../patterns/AiSurface";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import type { IconName } from "../../ui/Icon";
import { Text } from "../../ui/Text";

/** A request held back only because its message carries a warning: the user may let it go, for this message until the app is closed. */
export function AiWarning({ icon, messageId, onAllowed, onDiscard }: { icon: IconName; messageId: number; onAllowed: () => void; onDiscard?: () => void }) {
  const allowAi = useApp((s) => s.allowAi);
  return (
    <AiSurface icon={icon} title="This message carries a warning" radius={12}>
      <Text tone="secondary">Nothing was sent to the AI. The message may not be from who it says, so do not rely on what the AI makes of it.</Text>
      <div className="flex gap-2 pt-2">
        <Button size={36} onClick={() => (allowAi(messageId), onAllowed())}>Use AI anyway</Button>
        {onDiscard && <Button variant="subtle" size={36} onClick={onDiscard}>Discard</Button>}
      </div>
    </AiSurface>
  );
}
