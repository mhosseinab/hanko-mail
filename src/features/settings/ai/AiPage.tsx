import { useEffect, useState } from "react";
import { SettingsPage } from "../../../patterns/SettingsPage";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { Divider } from "../../../ui/Divider";
import { Tabs } from "../../../ui/Tabs";
import { Text } from "../../../ui/Text";
import { AiConnection } from "./AiConnection";
import { AiFeatures } from "./AiFeatures";
import { AiPrivacy } from "./AiPrivacy";
import { AiMemory } from "./AiMemory";

// Settings · AI & privacy (plan D07, D08, D09, D20): the main switch (asks first), three tabs.
export function AiPage({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const [asking, setAsking] = useState(false);
  const on = s.settings.ai_consent === "yes";
  const tab = s.aiTab === "connection" ? "features" : s.aiTab;
  useEffect(() => void s.loadAi(), []);
  const n = (id: string) => (nodes ? id : undefined);
  return (
    <SettingsPage
      title="AI & privacy"
      node={n("13:1454")}
      parts={{ status: n("13:1457"), toggle: n("13:1459"), subtitle: n("13:1461") }}
      status={on ? { text: "AI is on", tone: "success" } : { text: "AI is off", tone: "neutral" }}
      toggle={{ checked: on, onChange: (v) => (v ? setAsking(true) : void s.setSetting("ai_consent", "no")), label: "Use AI" }}
      subtitle="A little help with your mail. Always on your terms."
    >
      <div className="flex flex-col gap-6">
        <Tabs
          look="button"
          label="AI settings"
          value={tab}
          onChange={(t) => s.setAiTab(t)}
          node={n("13:1462")}
          tabs={[
            { value: "features", label: "Model & features" },
            { value: "privacy", label: "What may be sent" },
            { value: "memory", label: "Memory" },
          ]}
        />
        <Divider />
      </div>
      {s.aiTab === "features" && <AiFeatures nodes={nodes} />}
      {s.aiTab === "connection" && <AiConnection />}
      {s.aiTab === "privacy" && <AiPrivacy nodes={nodes} />}
      {s.aiTab === "memory" && <AiMemory nodes={nodes} />}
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
