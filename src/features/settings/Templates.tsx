import { useEffect, useRef, useState } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { EditorBox } from "../../ui/EditorBox";
import { Field } from "../../ui/Field";
import { ListCard } from "../../ui/ListCard";
import { RichEditor, type EditorCommands } from "../../ui/RichEditor";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { fillsLeft } from "../../lib/fills";
import type { SavedTemplate } from "../../types";

// Settings · Signatures, second part: templates. The same list and editor as signatures, with a
// subject and a Fill-in tool that marks the selection as a fill-in the composer Tabs between.

const blank: SavedTemplate = { id: 0, name: "", subject: "", html: "" };
const plain = (html: string) => (new DOMParser().parseFromString(html.replace(/<\/p>/gi, " "), "text/html").body.textContent ?? "").trim().slice(0, 60);

export function Templates() {
  const s = useApp();
  const [chosen, setChosen] = useState<number | null>(null);
  const editing = s.templates.find((x) => x.id === chosen) ?? (chosen === 0 ? blank : s.templates[0] ?? blank);
  const [name, setName] = useState(editing.name);
  const [subject, setSubject] = useState(editing.subject);
  const html = useRef(editing.html);
  const commands = useRef<EditorCommands | null>(null);
  useEffect(() => {
    setName(editing.name);
    setSubject(editing.subject);
    html.current = editing.html;
  }, [editing.id]);
  const save = async () => {
    const id = await s.saveTemplate({ ...editing, name: name.trim(), subject, html: html.current });
    if (id !== null) (setChosen(id), s.showToast("Template saved"));
  };
  return (
    <section aria-label="Templates" className="flex items-start gap-6 pt-4">
      <div className="flex w-[320px] shrink-0 flex-col gap-2">
        <div className="flex h-6 items-center"><Text variant="heading" as="h2">Your templates</Text></div>
        {s.templates.map((x) => {
          const n = fillsLeft(x.html);
          return <ListCard key={x.id} title={x.name} detail={n ? `${n} fill-in${n === 1 ? "" : "s"} · ${plain(x.html)}` : plain(x.html)} selected={x.id === editing.id} onClick={() => setChosen(x.id)} />;
        })}
        <div className="flex pt-1"><Button onClick={() => setChosen(0)}>New template</Button></div>
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-4">
        <Field label="Template name" value={name} onChange={setName} placeholder="Weekly status" />
        <Field label="Subject (used when the message has none)" value={subject} onChange={setSubject} />
        <EditorBox
          label="Template"
          tools={
            <>
              {(["bold", "italic", "bulletList"] as const).map((m) => (
                <TextButton key={m} label={{ bold: "Bold", italic: "Italic", bulletList: "List" }[m]} onClick={() => commands.current?.toggle(m)} />
              ))}
              <TextButton label="Fill-in" onClick={() => commands.current?.fill()} />
            </>
          }
        >
          <RichEditor key={editing.id} initial={editing.html} label="Template text" onChange={(h) => (html.current = h)} onEditor={(c) => (commands.current = c)} />
        </EditorBox>
        <Text variant="small" tone="secondary">Select words and press Fill-in to leave them for the writer: Tab moves between fill-ins in a message.</Text>
        <div className="flex h-10 items-center gap-3">
          <Button variant="primary" size={40} disabled={!name.trim()} onClick={() => void save()}>Save template</Button>
          {editing.id !== 0 && <Button variant="subtle" size={40} onClick={() => (void s.deleteTemplate(editing.id), setChosen(null))}>Delete</Button>}
        </div>
      </div>
    </section>
  );
}
