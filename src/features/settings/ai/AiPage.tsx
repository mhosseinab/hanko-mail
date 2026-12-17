import { useEffect, useState } from "react";
import { aiModelReady } from "../../../lib/ai";
import { SettingsPage } from "../../../patterns/SettingsPage";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { Divider } from "../../../ui/Divider";
import { Tabs } from "../../../ui/Tabs";
import { Text } from "../../../ui/Text";
import { AiConnection } from "./AiConnection";
import { AiFeatures } from "./AiFeatures";
import { AiHistory } from "./AiHistory";
import { AiPrivacy } from "./AiPrivacy";
import { AiMemory } from "./AiMemory";
import { ReadFilesDialog } from "./ReadFilesDialog";

// Settings · AI & privacy: the main switch (asks first), three tabs.
export function AiPage() {
  const s = useApp();
  const [asking, setAsking] = useState(false);
  const on = s.settings.ai_consent === "yes";
  const tab = s.aiTab === "connection" ? "features" : s.aiTab;
  useEffect(() => void s.loadAi(), []);
  return (
    <SettingsPage
      title="AI & privacy"
     
      status={on && aiModelReady(s.settings) ? { text: "AI is on", tone: "success" }
        : { text: on ? "No model selected" : "AI is off", tone: "neutral" }}
      toggle={{ checked: on, onChange: (v) => (v ? setAsking(true) : void s.setSetting("ai_consent", "no")), label: "Use AI" }}
      subtitle="A little help with your mail. Always on your terms."
    >
      <div className="flex flex-col gap-6">
        <Tabs
          look="button"
          label="AI settings"
          value={tab}
          onChange={(t) => s.setAiTab(t)}
          tabs={[
            { value: "features", label: "Model & features" },
            { value: "privacy", label: "What may be sent" },
            { value: "memory", label: "Memory" },
            { value: "history", label: "History" },
          ]}
        />
        {s.aiTab !== "history" && <Divider />}
      </div>
      {s.aiTab === "features" && <AiFeatures />}
      {s.aiTab === "connection" && <AiConnection />}
      {s.aiTab === "privacy" && <AiPrivacy />}
      {s.aiTab === "memory" && <AiMemory />}
      {s.aiTab === "history" && <AiHistory />}
      <ReadFilesDialog />
      <Dialog open={asking} onClose={() => setAsking(false)} label="Turn on AI" width={520}>
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading" as="h2">Turn on AI?</Text>
          <Text tone="secondary">When you ask for a summary, a draft or an answer, the text needed for it is sent to the AI you choose. Nothing is sent until you ask, and with “Preview before sharing” you see each request first. You can turn AI off at any time.</Text>
          <div className="flex justify-end gap-2">
            <Button onClick={() => setAsking(false)}>Not now</Button>
            <Button variant="primary" onClick={() => (void s.setSetting("ai_consent", "yes"), setAsking(false))}>Turn on AI</Button>
          </div>
        </div>
      </Dialog>
    </SettingsPage>
  );
}
