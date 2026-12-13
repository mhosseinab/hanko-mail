import { useApp } from "../../../state";
import { Icon } from "../../../ui/Icon";
import { Switch } from "../../../ui/Switch";
import { Text } from "../../../ui/Text";
import { Well } from "../../../ui/Well";

/** How far Ask Hanko reads by itself. With requests reviewed, it always asks, so the switch waits for that. */
export function ReadMoreSwitch() {
  const { settings, setSetting } = useApp();
  const reviewed = settings.ai_preview !== "off";
  const on = settings.ai_read_more !== "off";
  const said = reviewed
    ? "While requests are previewed, Hanko asks before it reads more than the best matches."
    : on
      ? "When six messages are not enough, Hanko reads on by itself: up to 100 for a sum, up to 30 for other questions. Beyond that it asks."
      : "Hanko reads the six best matches, and asks before it reads the others.";
  return (
    <Well tone="ai">
      <div className="flex min-h-[104px] items-center gap-4 px-6 py-4">
        <Icon name="mail" size={20} tone="ai" />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <Text variant="strong">Read more mail without asking</Text>
          <Text tone="secondary">{said}</Text>
        </span>
        <Switch label="Read more mail without asking" checked={on && !reviewed} disabled={reviewed} onChange={(v) => void setSetting("ai_read_more", v ? "on" : "off")} />
        <span className="w-[18px] shrink-0" />
      </div>
    </Well>
  );
}
