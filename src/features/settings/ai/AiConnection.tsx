import { useEffect, useState } from "react";
import { activeProvider, providers, type AiProvider } from "../../../lib/aiProviders";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Divider } from "../../../ui/Divider";
import { Field } from "../../../ui/Field";
import { Select } from "../../../ui/Select";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";

// AI connection: the saved providers, one in use, and the form of the one being edited
// (server, model, key, thinking, Test connection, Save). Switching keeps every key.
// The design's paid HankoMail AI card was removed.

const THINKING = [{ value: "on", label: "Always" }, { value: "plan", label: "Only when planning" }, { value: "off", label: "Off" }];
const BLANK: AiProvider = { id: "", name: "", server: "", model: "", thinking: "on" };

export function AiConnection() {
  const s = useApp();
  const list = providers(s.settings);
  const active = activeProvider(s.settings);
  const [editing, setEditing] = useState(active);
  useEffect(() => void s.loadAiProviderKeys(), [s.settings.ai_providers, active]);
  return (
    <>
      <Card form>
        <div className="flex h-10 items-center gap-2">
          <span className="flex-1"><Text variant="heading" as="h2">AI providers</Text></span>
          <Button variant="primary" onClick={() => setEditing("new")}>Add provider</Button>
        </div>
        <Text tone="secondary">Keep several model servers with their keys, and switch with one click. Requests go only to the one in use.</Text>
        {list.length > 0 && (
          <div role="list" aria-label="AI providers" className="flex flex-col gap-3">
            {list.map((p, i) => (
              <div role="listitem" key={p.id} className="flex flex-col gap-3">
                {i > 0 && <Divider />}
                <div className="flex items-center gap-3">
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <Text variant="strong">{p.name}</Text>
                    <Text variant="small" tone="secondary">{`${p.server} · ${p.model} · ${keyText(p.id === active ? !!s.aiStatus?.hasKey : !!s.aiProviderKeys[p.id])}`}</Text>
                  </span>
                  {p.id === active ? <Tag tone="success">In use</Tag> : <Button label={`Use this · ${p.name}`} onClick={() => void s.switchAiProvider(p.id).then(() => setEditing(p.id))}>Use this</Button>}
                  <Button label={`Edit · ${p.name}`} pressed={editing === p.id} onClick={() => setEditing(p.id)}>Edit</Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Card>
      <ProviderForm key={editing} provider={list.find((p) => p.id === editing) ?? BLANK} inUse={editing === active || (!active && editing !== "new")} onSaved={setEditing} />
    </>
  );
}

const keyText = (has: boolean) => (has ? "key saved" : "no key");

function ProviderForm({ provider, inUse, onSaved }: { provider: AiProvider; inUse: boolean; onSaved: (id: string) => void }) {
  const s = useApp();
  const [p, setP] = useState(provider);
  const [key, setKey] = useState("");
  const edit = (k: keyof AiProvider) => (v: string) => setP({ ...p, [k]: v });
  const ready = !!p.server.trim() && !!p.model.trim();
  const hasKey = inUse ? !!s.aiStatus?.hasKey : !!s.aiProviderKeys[p.id];
  const save = async () => {
    const id = await s.saveAiProvider(p, key);
    if (id === null) return;
    setKey("");
    s.showToast(`${p.name.trim() || "The provider"} is saved.`);
    onSaved(id);
  };
  const heading = inUse ? "Your own model" : p.id ? `Edit · ${provider.name}` : "New provider";
  return (
    <Card form>
      <div className="flex h-6 items-center gap-2">
        <span className="flex-1"><Text variant="heading" as="h2">{heading}</Text></span>
        {inUse && <Tag tone={s.aiStatus?.configured ? "success" : "neutral"}>{s.aiStatus?.configured ? "Connected" : "Not set up"}</Tag>}
      </div>
      <Text tone="secondary">Any server that speaks the OpenAI API: a hosted service with your own key, or a model on this computer such as Ollama.</Text>
      <Field label="Name" value={p.name} onChange={edit("name")} placeholder="Work, Ollama, OpenAI…" />
      <Field label="Server address" value={p.server} onChange={edit("server")} placeholder="http://localhost:11434/v1" />
      <Field label="Model" value={p.model} onChange={edit("model")} placeholder="llama3.1:8b" />
      <Field label="API key" type="password" value={key} onChange={setKey} placeholder={hasKey ? "Saved · type to change" : "Not needed for a local server"} />
      <Select label="Thinking" value={THINKING.some((t) => t.value === p.thinking) ? p.thinking : "on"} options={THINKING} onChange={edit("thinking")} />
      <div className="flex h-10 items-center gap-3">
        {inUse && <Button disabled={!ready} onClick={() => void s.aiTest({ server: p.server, model: p.model, key }).then(() => setKey(""))}>Test connection</Button>}
        <Button variant="primary" size={40} disabled={!ready} onClick={() => void save()}>Save</Button>
        {!inUse && p.id && <Button onClick={() => void s.removeAiProvider(p.id).then(() => onSaved(activeProvider(useApp.getState().settings)))}>Remove provider</Button>}
        <span className="flex-1" />
        {inUse && s.aiTested && <Tag tone={s.aiTested.ok ? "success" : "danger"}>{s.aiTested.text}</Tag>}
      </div>
      <Text variant="small" tone="secondary">Requests go only to the provider in use. Each key is kept in your system keychain; removing a provider deletes its key.</Text>
    </Card>
  );
}
