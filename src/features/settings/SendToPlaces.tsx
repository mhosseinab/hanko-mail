import { useState } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { placeList, placeProblem } from "../../lib/places";

// The places a message can be sent to: a name and an https web address each, such as an
// incoming webhook of Slack, Zapier or n8n. Used from Settings · Mail.
export function SendToPlaces({ open, onClose }: { open: boolean; onClose: () => void }) {
  const s = useApp();
  const places = placeList(s.settings.send_to_places);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const add = () => {
    const p = placeProblem(url);
    setProblem(p);
    if (p || !name.trim()) return;
    void s.setPlaces([...places, { name: name.trim(), url: url.trim() }]);
    (setName(""), setUrl(""));
  };
  return (
    <Dialog open={open} onClose={onClose} label="Send to" width={560}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading" as="h2">Send to</Text>
        <Text tone="secondary">A message's subject, sender and date, and its text if you choose, go to these addresses only when you pick one from the message's menu and press Send.</Text>
        <div role="list" aria-label="Places" className="flex max-h-[240px] flex-col gap-1 overflow-y-auto">
          {places.length === 0 && <Text tone="muted">None yet.</Text>}
          {places.map((p, i) => (
            <div key={`${p.name}${i}`} role="listitem" className="flex h-10 items-center gap-3">
              <span className="min-w-0 flex-1"><Text truncate>{`${p.name} · ${p.url}`}</Text></span>
              <Button label={`Remove ${p.name}`} onClick={() => void s.setPlaces(places.filter((_, j) => j !== i))}>Remove</Button>
            </div>
          ))}
        </div>
        <form className="flex items-end gap-2" onSubmit={(e) => (e.preventDefault(), add())}>
          <div className="w-40"><Field label="Name" value={name} onChange={setName} placeholder="Tasks" /></div>
          <div className="min-w-0 flex-1"><Field label="Web address" value={url} onChange={setUrl} error={problem ?? undefined} placeholder="https://" /></div>
          <Button type="submit" disabled={!name.trim() || !url.trim()}>Add</Button>
        </form>
        <div className="flex justify-end"><Button variant="primary" onClick={onClose}>Done</Button></div>
      </div>
    </Dialog>
  );
}
