import { useState } from "react";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";

// A list of addresses or domains kept in a setting (image senders, blocked senders): remove one,
// or add one. Used from Settings · Mail.
export function ManageList({ open, onClose, title, text, entries, onChange, adding }: { open: boolean; onClose: () => void; title: string; text: string; entries: string[]; onChange: (entries: string[]) => void; adding: string }) {
  const [typed, setTyped] = useState("");
  const add = () => {
    const v = typed.trim().toLowerCase();
    if (v && !entries.includes(v)) onChange([...entries, v]);
    setTyped("");
  };
  return (
    <Dialog open={open} onClose={onClose} label={title} width={520}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading" as="h2">{title}</Text>
        <Text tone="secondary">{text}</Text>
        <div role="list" aria-label={title} className="flex max-h-[300px] flex-col gap-1 overflow-y-auto">
          {entries.length === 0 && <Text tone="muted">None yet.</Text>}
          {entries.map((e) => (
            <div key={e} role="listitem" className="flex h-10 items-center gap-3">
              <span className="min-w-0 flex-1"><Text truncate>{e}</Text></span>
              <Button variant="subtle" size={32} onClick={() => onChange(entries.filter((x) => x !== e))}>Remove</Button>
            </div>
          ))}
        </div>
        <div className="flex items-end gap-2">
          <div className="min-w-0 flex-1"><Field label={adding} value={typed} onChange={setTyped} placeholder="name@example.com or example.com" /></div>
          <Button onClick={add} disabled={!typed.trim()}>Add</Button>
        </div>
        <div className="flex justify-end"><Button variant="primary" onClick={onClose}>Done</Button></div>
      </div>
    </Dialog>
  );
}
