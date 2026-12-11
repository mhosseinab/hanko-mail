import { useEffect, useRef, useState } from "react";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { EditorBox } from "../../ui/EditorBox";
import { Field } from "../../ui/Field";
import { ListCard } from "../../ui/ListCard";
import { RichEditor, type EditorCommands } from "../../ui/RichEditor";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { SavedSignature } from "../../types";
import { LinkDialog } from "../compose/LinkDialog";
import { SignatureDefaults } from "./SignatureDefaults";

// Settings · Signatures (plan D13, Figma 28:2088): the list, the editor (the composer's text editor),
// and which one each account uses. A signature's picture and layout are kept as they are.

const blank: SavedSignature = { id: 0, name: "", html: "", layout: "text", image: "", rawHtml: false };
const firstLine = (html: string) => (new DOMParser().parseFromString(html.replace(/<br\s*\/?>/gi, " · ").replace(/<\/p>/gi, " · "), "text/html").body.textContent ?? "").replace(/(\s·\s)+$/, "").slice(0, 60);

export function Signatures({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const [chosen, setChosen] = useState<number | null>(null);
  const editing = s.signatures.find((x) => x.id === chosen) ?? (chosen === 0 ? blank : s.signatures[0] ?? blank);
  const [name, setName] = useState(editing.name);
  const [link, setLink] = useState(false);
  const html = useRef(editing.html);
  const commands = useRef<EditorCommands | null>(null);
  useEffect(() => {
    setName(editing.name);
    html.current = editing.html;
  }, [editing.id]);
  const save = async () => {
    const id = await s.saveSignature({ ...editing, name: name.trim(), html: html.current });
    if (id !== null) (setChosen(id), s.showToast("Signature saved"));
  };
  return (
    <SettingsPage title="Signatures" subtitle="Text added to the end of your mail. Each account can have its own.">
      <div className="flex items-start gap-6">
        <div data-node={nodes ? "28:2265" : undefined} className="flex w-[320px] shrink-0 flex-col gap-2">
          <div className="flex h-6 items-center"><Text variant="heading" as="h2">Your signatures</Text></div>
          {s.signatures.map((x) => (
            <ListCard key={x.id} title={x.name} detail={firstLine(x.html)} selected={x.id === editing.id} onClick={() => setChosen(x.id)} />
          ))}
          <div className="flex pt-1">
            <Button onClick={() => setChosen(0)}>New signature</Button>
          </div>
        </div>
        <div data-node={nodes ? "28:2283" : undefined} className="flex min-w-0 flex-1 flex-col gap-4">
          <Field label="Name" value={name} onChange={setName} placeholder="Work, Personal…" />
          {editing.rawHtml ? (
            <Text tone="secondary">This signature is written in HTML. It is kept as it is; change it in the classic settings.</Text>
          ) : (
            <EditorBox
              label="Signature"
              tools={
                <>
                  {(["bold", "italic", "underline", "bulletList"] as const).map((m) => (
                    <TextButton key={m} label={{ bold: "Bold", italic: "Italic", underline: "Underline", bulletList: "List" }[m]} onClick={() => commands.current?.toggle(m)} />
                  ))}
                  <TextButton label="Link" onClick={() => setLink(true)} />
                </>
              }
            >
              <RichEditor key={editing.id} initial={editing.html} label="Signature text" onChange={(h) => (html.current = h)} onEditor={(c) => (commands.current = c)} />
            </EditorBox>
          )}
          <SignatureDefaults />
          <div className="flex h-10 items-center gap-3">
            <Button variant="primary" size={40} disabled={!name.trim()} onClick={() => void save()}>Save signature</Button>
            {editing.id !== 0 && <Button variant="subtle" size={40} onClick={() => (void s.deleteSignature(editing.id), setChosen(null))}>Delete</Button>}
          </div>
        </div>
      </div>
      <LinkDialog open={link} onClose={() => setLink(false)} onLink={(href) => commands.current?.setLink(href)} />
    </SettingsPage>
  );
}
