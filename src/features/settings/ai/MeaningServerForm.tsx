import { useState } from "react";
import { isOnThisComputer } from "../../../lib/servers";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Field } from "../../../ui/Field";
import { Select } from "../../../ui/Select";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";

export interface ServerDraft {
  address: string;
  model: string;
  key: string;
}

/** A service only fills in the address. */
const SERVICES = [
  { value: "https://openrouter.ai/api/v1", label: "OpenRouter" },
  { value: "https://api.openai.com/v1", label: "OpenAI" },
  { value: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", label: "Qwen (Alibaba Model Studio), international" },
  { value: "https://dashscope.aliyuncs.com/compatible-mode/v1", label: "Qwen (Alibaba Model Studio), Beijing" },
  { value: "http://localhost:11434/v1", label: "Ollama on this computer" },
  { value: "", label: "Another address" },
];

/** Why mail cannot go to this address. Unencrypted only to this computer. */
export function serverError(address: string): string | null {
  const url = URL.canParse(address.trim()) ? new URL(address.trim()) : null;
  if (url?.protocol === "https:" || (url?.protocol === "http:" && isOnThisComputer(url.hostname))) return null;
  return url?.protocol === "http:" ? "The address must start with https://." : "Enter a full address that starts with https://.";
}

/** The server that searches by meaning. Nothing is sent while typing: only by Test, and only a made-up sentence. */
export function MeaningServerForm({ value: v, onChange }: { value: ServerDraft; onChange: (v: ServerDraft) => void }) {
  const s = useApp();
  const [left, setLeft] = useState(false);
  const [tested, setTested] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const wrong = serverError(v.address);
  const address = v.address.trim();
  const saved = !!s.meaningServer?.hasKey && s.meaningServer.address === address;
  const typed = JSON.stringify(v);
  const result = !testing && tested === typed ? s.meaningTested : null;
  const test = async () => {
    setTested(typed);
    setTesting(true);
    await s.testMeaningServer(v, v.key || null);
    setTesting(false);
  };
  return (
    <Card form>
      <Select label="Service" value={SERVICES.find((x) => x.value === address)?.value ?? ""} options={SERVICES} onChange={(a) => onChange({ ...v, address: a })} />
      <Field label="Address" type="url" value={v.address} placeholder="https://" error={left && v.address && wrong ? wrong : undefined} onBlur={() => setLeft(true)} onChange={(a) => onChange({ ...v, address: a })} />
      <Field label="Name of the model" value={v.model} onChange={(model) => onChange({ ...v, model })} />
      <Field label="Key" type="password" value={v.key} placeholder={saved ? "Saved · type to change" : undefined} onChange={(key) => onChange({ ...v, key })} />
      <div className={`flex ${s.narrow ? "flex-col items-start" : "items-center"} gap-3`}>
        <Button size={s.narrow ? 44 : 36} wide={s.narrow} disabled={testing || !!wrong || !v.model.trim()} onClick={() => void test()}>{testing ? "Testing…" : "Test"}</Button>
        <span role="status" className="min-w-0">{result && (result.ok ? <Tag tone="success">The server answered</Tag> : <Text tone="danger">{result.text}</Text>)}</span>
      </div>
      <Text variant="small" tone="secondary" as="p">Test sends one made-up sentence and the key above to this address, and nothing from your mail. The key is kept in your system keychain, apart from the key of your AI connection.</Text>
    </Card>
  );
}
