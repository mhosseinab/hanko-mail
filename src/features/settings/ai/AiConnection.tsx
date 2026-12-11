import { useState } from "react";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Field } from "../../../ui/Field";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";

// AI connection (plan D20, Figma 31:2857): your own model (server, model, key, Test connection, Save).
// The design's paid HankoMail AI card (31:3021) was removed; this card takes the whole width.

export function AiConnection() {
  const s = useApp();
  const ready = !!s.aiStatus?.configured;
  const [server, setServer] = useState(s.settings.ai_server ?? "");
  const [model, setModel] = useState(s.settings.ai_model ?? "");
  const [key, setKey] = useState("");
  return (
    <Card form>
      <div className="flex h-6 items-center gap-2">
        <span className="flex-1"><Text variant="heading" as="h2">Your own model</Text></span>
        <Tag tone={ready ? "success" : "neutral"}>{ready ? "Connected" : "Not set up"}</Tag>
      </div>
      <Text tone="secondary">Any server that speaks the OpenAI API: a hosted service with your own key, or a model on this computer such as Ollama.</Text>
      <Field label="Server address" value={server} onChange={setServer} placeholder="http://localhost:11434/v1" />
      <Field label="Model" value={model} onChange={setModel} placeholder="llama3.1:8b" />
      <Field label="API key" type="password" value={key} onChange={setKey} placeholder={s.aiStatus?.hasKey ? "Saved · type to change" : "Not needed for a local server"} />
      <div className="flex h-10 items-center gap-3">
        <Button disabled={!server.trim() || !model.trim()} onClick={() => void s.aiTest({ server, model, key }).then(() => setKey(""))}>Test connection</Button>
        <Button variant="primary" size={40} disabled={!server.trim() || !model.trim()} onClick={() => void s.aiSaveOwn(server, model, key).then(() => setKey(""))}>Save</Button>
        <span className="flex-1" />
        {s.aiTested && <Tag tone={s.aiTested.ok ? "success" : "danger"}>{s.aiTested.text}</Tag>}
      </div>
      <Text variant="small" tone="secondary">Requests go only to this address. The key is kept in your system keychain.</Text>
    </Card>
  );
}
