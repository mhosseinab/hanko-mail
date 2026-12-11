import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Icon } from "../../../ui/Icon";
import { ProviderCard } from "../../../ui/ProviderCard";
import { SettingRow } from "../../../ui/SettingRow";
import { Switch } from "../../../ui/Switch";
import { Text } from "../../../ui/Text";
import { TextButton } from "../../../ui/TextButton";
import { Well } from "../../../ui/Well";

// Model & features (plan D07, Figma 13:1308): the user's model, the three features, a way to privacy.
// The design's choice of a paid HankoMail AI (13:1485, 13:1486) was removed: only your own model remains.
export function AiFeatures({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const on = (k: string) => s.settings[k] !== "off";
  const flip = (k: string) => (v: boolean) => void s.setSetting(k, v ? "on" : "off");
  const connect = () => s.setAiTab("connection");
  const ready = !!s.aiStatus?.configured;
  return (
    <>
      <div className="flex h-6 items-center"><Text variant="heading" as="h2">Your AI connection</Text></div>
      <ProviderCard title="Your own model" text={ready ? `Connected to ${s.aiStatus?.host || "your server"} and ready when you ask.` : "Connect an AI service or a local model, with your own key."} selected={ready} onClick={connect} link={<TextButton link label="Set up connection →" onClick={connect} />} />
      <Card roomy node={n("13:1501")}>
        <SettingRow dense title="Conversation summaries" description="Catch up on a thread when you choose." node={n("13:1502")}>
          <Switch label="Conversation summaries" checked={on("ai_summaries")} onChange={flip("ai_summaries")} />
        </SettingRow>
        <SettingRow dense title="Writing assistance" description="Draft a reply or refine what you’ve already written." node={n("13:1509")}>
          <Switch label="Writing assistance" checked={on("ai_write")} onChange={flip("ai_write")} />
        </SettingRow>
        <SettingRow dense title="Questions about your mail" description="Find answers with links to the messages they came from." node={n("13:1516")}>
          <Switch label="Questions about your mail" checked={on("ai_ask")} onChange={flip("ai_ask")} />
        </SettingRow>
      </Card>
      <Well tone="subtle" node={n("13:1522")}>
        <div className="flex h-[60px] items-center gap-4">
          <Icon name="shield-check" size={20} tone="success" />
          <span className="flex min-w-0 flex-1 flex-col gap-1">
            <Text variant="strong">You choose what Hanko can use</Text>
            <Text tone="secondary">Preview requests and keep specific accounts, folders or senders out.</Text>
          </span>
          <Button width={186} onClick={() => s.setAiTab("privacy")} node={n("13:1530")}>Review privacy</Button>
          <span className="w-14 shrink-0" />
        </div>
      </Well>
      <Text variant="small" tone="secondary" node={n("13:1536")}>AI is optional. Turning it off keeps all regular mail features available.</Text>
    </>
  );
}
