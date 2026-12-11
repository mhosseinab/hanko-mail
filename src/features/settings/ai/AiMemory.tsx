import { useEffect, useState } from "react";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Avatar } from "../../../ui/Avatar";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { Field } from "../../../ui/Field";
import { Icon } from "../../../ui/Icon";
import { IconButton } from "../../../ui/IconButton";
import { Text } from "../../../ui/Text";
import { TextArea } from "../../../ui/TextArea";
import { TextButton } from "../../../ui/TextButton";
import { Well } from "../../../ui/Well";
import { initialsOf } from "../../mail-list/rows";

// Memory (plan D09, Figma 14:1537): what is remembered about you and the people you write with,
// each note editable; a note the AI proposed waits for Keep or Dismiss (E4); changes can be undone.

const YOU = "you";
const CARDS = ["14:1736", "14:1756"];

export function AiMemory({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  useEffect(() => void s.loadMemory(), []);
  const you = s.memory.find((m) => m.address === YOU)?.notes.join("\n") ?? "";
  const [about, setAbout] = useState(you);
  useEffect(() => setAbout(you), [you]);
  const [editing, setEditing] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [adding, setAdding] = useState(false);
  const [who, setWho] = useState("");
  const [note, setNote] = useState("");
  const people = s.memory.filter((m) => m.address !== YOU);
  const lines = (t: string) => t.split("\n").map((l) => l.trim()).filter(Boolean);
  const label = (address: string) => s.memory.find((m) => m.address === address)?.name || address;
  const save = () => {
    if (editing) void s.saveNotes(editing, lines(draft)).then(() => setEditing(null));
    else void s.saveNotes(YOU, lines(about));
  };
  return (
    <>
      <Well tone="subtle" node={n("14:1713")}>
        <div className="flex h-8 items-center gap-4">
          <Icon name="shield-check" size={20} tone="success" />
          <Text tone="secondary">Memory is stored on this device. You can edit or delete every note.</Text>
        </div>
      </Well>
      <div data-node={n("14:1719")} className="flex flex-col gap-3">
        <Text variant="heading" as="h2">About you</Text>
        <TextArea label="About you" hideLabel value={about} onChange={setAbout} node={n("14:1721")} placeholder="How you like to write, in a few short lines." />
      </div>
      <div data-node={n("14:1723")} className="flex h-8 items-center">
        <span className="flex-1"><Text variant="heading" as="h2">People you write with</Text></span>
        <Button variant="subtle" size={32} iconStart="plus" onClick={() => setAdding(true)} node={n("14:1726")}>Add a note</Button>
      </div>
      <div data-node={n("14:1735")} className="grid grid-cols-2 gap-4">
        {people.map((p, i) => (
          <Card form key={p.address} node={n(CARDS[i] ?? "")}>
            <div className="-m-1 flex min-h-[100px] flex-col gap-3">
            <div className="flex items-center gap-3">
              <Avatar initials={initialsOf(p.name || p.address)} />
              <span className="flex-1"><Text variant="strong">{p.name || p.address}</Text></span>
              <IconButton icon="pencil" label={`Edit the notes on ${p.name || p.address}`} onClick={() => (setEditing(p.address), setDraft(p.notes.join("\n")))} />
              <IconButton icon="trash" label={`Forget ${p.name || p.address}`} onClick={() => void s.saveNotes(p.address, [])} />
            </div>
            {editing === p.address ? (
              <TextArea label={`Notes on ${p.name || p.address}`} hideLabel value={draft} onChange={setDraft} rows={2} />
            ) : (
              p.notes.map((t) => <Text key={t} tone="secondary">{t}</Text>)
            )}
          </div>
          </Card>
        ))}
      </div>
      {s.pendingNotes.map((p) => (
        <Well key={`${p.about}-${p.note}`} tone="ai" node={n("14:1776")}>
          <div className="flex h-[90px] items-center gap-4 px-6">
            <Icon name="sparkles" size={18} tone="ai" />
            <span className="flex min-w-0 flex-1 flex-col gap-1">
              <Text variant="small" tone="ai">{p.about === YOU ? "Suggested about you, from your last draft" : `Suggested about ${label(p.about)}, from your last draft`}</Text>
              <Text>{p.note}</Text>
            </span>
            <Button size={36} width={62} onClick={() => void s.keepNote(p)} node={n("14:1783")}>Keep</Button>
            <Button variant="subtle" size={36} onClick={() => void s.dismissNote(p)} node={n("14:1789")}>Dismiss</Button>
            <span className="w-[34px] shrink-0" />
          </div>
        </Well>
      ))}
      <div className="flex items-center gap-3">
        <Button variant="primary" size={40} width={150} onClick={save} node={n("14:1796")}>Save changes</Button>
        <Text variant="small" tone="secondary" node={n("14:1804")}>You can undo memory changes.</Text>
        <span className="flex-1" />
        <TextButton label="Undo the last change" onClick={() => void s.undoMemory()} />
      </div>
      <Dialog open={adding} onClose={() => setAdding(false)} label="Add a note" width={480}>
        <div className="flex flex-col gap-4 p-6">
          <Text variant="heading" as="h2">Add a note</Text>
          <Field label="Their address" type="email" value={who} onChange={setWho} placeholder="name@example.com" />
          <Field label="Note" value={note} onChange={setNote} placeholder="Works on the product launches." />
          <div className="flex justify-end gap-2">
            <Button onClick={() => setAdding(false)}>Cancel</Button>
            <Button
              variant="primary"
              disabled={!who.includes("@") || !note.trim()}
              onClick={() => {
                const address = who.trim().toLowerCase();
                void s.saveNotes(address, [...(s.memory.find((m) => m.address === address)?.notes ?? []), note.trim()]);
                setAdding(false);
                setWho("");
                setNote("");
              }}
            >
              Add
            </Button>
          </div>
        </div>
      </Dialog>
    </>
  );
}
