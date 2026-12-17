import { LANGUAGES } from "../../../lib/languages";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Icon } from "../../../ui/Icon";
import { ProviderCard } from "../../../ui/ProviderCard";
import { Select } from "../../../ui/Select";
import { SettingRow } from "../../../ui/SettingRow";
import { Switch } from "../../../ui/Switch";
import { Text } from "../../../ui/Text";
import { TextButton } from "../../../ui/TextButton";
import { Well } from "../../../ui/Well";

// Model & features: the user's model, the three features, a way to privacy.
// The design's choice of a paid HankoMail AI was removed: only your own model remains.
// When the model thinks (setting ai_thinking): every step, only the first one, or never.
const AUTO_DRAFTS = [{ value: "off", label: "Off" }, { value: "priority", label: "Priority senders" }, { value: "focused", label: "Mail from people" }];
const TRANSLATE_TO = [{ value: "", label: "Ask each time" }, ...LANGUAGES.map((l) => ({ value: l.name, label: l.name }))];
const THINKING = [{ value: "on", label: "Always" }, { value: "plan", label: "Only when planning" }, { value: "off", label: "Off" }];
const THINKING_SAYS: Record<string, string> = {
  on: "The model thinks before each step: slower, and most careful with sums and dates.",
  plan: "The model thinks only while it plans where to look. Faster, but sums and dates can come out wrong.",
  off: "The model answers without thinking. Faster, but sums and dates can come out wrong.",
};

export function AiFeatures() {
  const s = useApp();
  const on = (k: string) => s.settings[k] !== "off";
  const looksUp = s.settings.ai_look_up === "on";
  const flip = (k: string) => (v: boolean) => void s.setSetting(k, v ? "on" : "off");
  const connect = () => s.setAiTab("connection");
  const ready = !!s.aiStatus?.configured;
  const thinking = THINKING_SAYS[s.settings.ai_thinking ?? ""] ? s.settings.ai_thinking! : "on";
  return (
    <>
      <div className="flex h-6 items-center"><Text variant="heading" as="h2">Your AI connection</Text></div>
      <ProviderCard title="Your own model" text={ready ? `Connected to ${s.aiStatus?.host || "your server"} and ready when you ask.` : "Connect an AI service or a local model, with your own key."} selected={ready} onClick={connect} link={<TextButton link label="Set up connection →" onClick={connect} />} />
      <Card roomy>
        <SettingRow dense title="Conversation summaries" description="Catch up on a thread when you choose.">
          <Switch label="Conversation summaries" checked={on("ai_summaries")} onChange={flip("ai_summaries")} />
        </SettingRow>
        <SettingRow dense title="Translation" description="Translate a message into your language when you choose.">
          <Switch label="Translation" checked={on("ai_translate")} onChange={flip("ai_translate")} />
        </SettingRow>
        <SettingRow dense title="Translate into" description="Messages are translated into this language without asking. Choose “Ask each time” to pick a language for each message.">
          <div className="w-50"><Select label="Translate into" hideLabel disabled={!on("ai_translate")} value={s.settings.ai_translate_to ?? ""} options={TRANSLATE_TO} onChange={(v) => void s.setSetting("ai_translate_to", v)} /></div>
        </SettingRow>
        <SettingRow dense title="Translate as plain text" description="A translation keeps the message’s formatting. Turn this on to get the words alone.">
          <Switch label="Translate as plain text" checked={s.settings.ai_translate_plain === "on"} disabled={!on("ai_translate")} onChange={flip("ai_translate_plain")} />
        </SettingRow>
        <SettingRow dense title="Writing assistance" description="Draft a reply or refine what you’ve already written.">
          <Switch label="Writing assistance" checked={on("ai_write")} onChange={flip("ai_write")} />
        </SettingRow>
        <SettingRow dense title="Suggested replies" description={s.settings.ai_preview === "off" ? "When new mail from a person arrives, your model writes a reply waiting for you to use or discard. Same masking and never-send list as Help me write." : "Turn off request previews to use this"}>
          <div className="w-50"><Select label="Suggested replies" hideLabel disabled={s.settings.ai_preview !== "off"} value={s.settings.ai_auto_drafts ?? "off"} options={AUTO_DRAFTS} onChange={(v) => void s.setSetting("ai_auto_drafts", v)} /></div>
        </SettingRow>
        <SettingRow dense title="Look up facts for a reply" description={looksUp ? `The AI can search all your mail while it writes a reply. What it finds is sent to ${s.aiStatus?.host || "the AI you connect"}, with personal details masked.` : "A reply is written from your note and the open conversation only."}>
          <Switch label="Look up facts for a reply" checked={looksUp} onChange={flip("ai_look_up")} />
        </SettingRow>
        <SettingRow dense title="Questions about your mail" description="Find answers with links to the messages they came from.">
          <Switch label="Questions about your mail" checked={on("ai_ask")} onChange={flip("ai_ask")} />
        </SettingRow>
        <SettingRow dense title="Thinking" description={THINKING_SAYS[thinking]}>
          <div className="w-50"><Select label="Thinking" hideLabel value={thinking} options={THINKING} onChange={(v) => void s.setSetting("ai_thinking", v)} /></div>
        </SettingRow>
      </Card>
      <Well tone="subtle">
        <div className={s.narrow ? "flex flex-col gap-3" : "flex h-[60px] items-center gap-4"}>
          <Icon name="shield-check" size={20} tone="success" />
          <span className="flex min-w-0 flex-1 flex-col gap-1">
            <Text variant="strong">You choose what Hanko can use</Text>
            <Text tone="secondary">Preview requests and keep specific accounts, folders or senders out.</Text>
          </span>
          <Button {...(s.narrow ? { size: 44, wide: true } : { width: 186 })} onClick={() => s.setAiTab("privacy")}>Review privacy</Button>
          {!s.narrow && <span className="w-14 shrink-0" />}
        </div>
      </Well>
      <Text variant="small" tone="secondary">AI is optional. Turning it off keeps all regular mail features available.</Text>
    </>
  );
}
