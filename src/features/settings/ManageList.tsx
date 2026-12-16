import { useState } from "react";
import { entryName, initialsOf } from "../../lib/senders";
import { DialogHeader } from "../../patterns/DialogHeader";
import { Avatar } from "../../ui/Avatar";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Field } from "../../ui/Field";
import { type IconName, type IconTone } from "../../ui/Icon";
import { Text } from "../../ui/Text";

// A list of addresses or domains kept in a setting (image senders, blocked senders, priority
// senders): remove one, or add one. Used from Settings · Mail. Each entry is a 56 px row with an
// amber avatar (initials, or @ for a domain), its name over the address, and Remove (frame 2b).
export function ManageList({ open, onClose, title, text, entries, onChange, adding, icon, iconTone, names = {} }: { open: boolean; onClose: () => void; title: string; text: string; entries: string[]; onChange: (entries: string[]) => void; adding: string; icon?: IconName; iconTone?: IconTone; names?: Record<string, string> }) {
  const [typed, setTyped] = useState("");
  const add = () => {
    const v = typed.trim().toLowerCase();
    if (v && !entries.includes(v)) onChange([...entries, v]);
    setTyped("");
  };
  return (
    <Dialog open={open} onClose={onClose} label={title} width={520}>
      <div className="flex flex-col">
        <DialogHeader title={title} icon={icon} iconTone={iconTone} onClose={onClose} />
        <div className="flex flex-col gap-5 px-6 pt-4 pb-[52px]">
          <div className="flex flex-col gap-2">
            <Text tone="secondary">{text}</Text>
            <div role="list" aria-label={title} className="flex max-h-[300px] flex-col overflow-y-auto">
              {entries.length === 0 && <Text tone="muted">None yet.</Text>}
              {entries.map((e) => {
                const name = entryName(e, names);
                return (
                  <div key={e} role="listitem" className="flex flex-col">
                    <div className="flex h-14 items-center gap-3">
                      <Avatar initials={initialsOf(name, e)} tone="warning" />
                      <span className="flex min-w-0 flex-1 flex-col">
                        <Text variant="label" truncate>{name}</Text>
                        <Text variant="small" tone="secondary" truncate>{e}</Text>
                      </span>
                      <Button label={`Remove ${e}`} width={80} onClick={() => onChange(entries.filter((x) => x !== e))}>Remove</Button>
                    </div>
                    <Divider />
                  </div>
                );
              })}
            </div>
          </div>
          <div className="flex items-end gap-2">
            <div className="min-w-0 flex-1"><Field label={adding} hideLabel value={typed} onChange={setTyped} placeholder="name@example.com or example.com" /></div>
            <Button size={40} iconStart="plus" onClick={add} disabled={!typed.trim()}>Add</Button>
          </div>
          <div className="flex justify-end pt-1"><Button variant="primary" size={40} width={80} onClick={onClose}>Done</Button></div>
        </div>
      </div>
    </Dialog>
  );
}
