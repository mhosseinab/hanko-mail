import { useRef, useState, type RefObject } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import type { EditorCommands, Marks } from "../../ui/RichEditor";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Draft } from "../../types";
import { LinkDialog } from "./LinkDialog";

// The composer in a narrow window (R04, 15:1962): back, the title and Send on top; Aa, attach,
// Link and discard at the foot. Send later stays in the wide composer and the outbox.

export function NarrowComposeBar({ title, onBack, node }: { title: string; onBack: () => void; node?: string }) {
  const send = useApp((s) => s.sendOpen);
  return (
    <div data-node={node} className="flex h-16 shrink-0 items-center gap-2 px-2 py-2.5">
      <IconButton icon="arrow-left" size={44} label="Back" onClick={onBack} />
      <h2 className="m-0 flex min-w-0 flex-1"><Text variant="heading" truncate>{title}</Text></h2>
      <span className="flex pr-2">
        <Button variant="primary" size={44} width={100} iconStart="send" onClick={() => void send()}>Send</Button>
      </span>
    </div>
  );
}

const MARKS: [keyof Marks & ("bold" | "italic" | "underline" | "bulletList" | "orderedList"), string][] = [
  ["bold", "Bold"],
  ["italic", "Italic"],
  ["underline", "Underline"],
  ["bulletList", "Bulleted list"],
  ["orderedList", "Numbered list"],
];

export function NarrowComposeTools({ draft, marks, commands, node }: { draft: Draft; marks: Marks; commands: RefObject<EditorCommands | null>; node?: string }) {
  const s = useApp();
  const [format, setFormat] = useState(false);
  const [link, setLink] = useState(false);
  const aa = useRef<HTMLSpanElement>(null);
  const attach = async () => {
    try {
      const files = await s.pickFiles();
      if (files.length) s.touchDraft({ ...draft, attachments: [...draft.attachments, ...files.filter((f) => !draft.attachments.includes(f))] });
    } catch (e) {
      s.showToast(String(e));
    }
  };
  return (
    <div data-node={node} className="flex h-[72px] shrink-0 items-center gap-3 px-4 py-3">
      <span ref={aa} className="flex">
        <TextButton label="Aa" big title="Formatting" onClick={() => setFormat(true)} />
      </span>
      <IconButton icon="paperclip" size={44} label="Attach files" onClick={() => void attach()} />
      <Button variant="subtle" size={44} width={56} onClick={() => (marks.link ? commands.current?.unsetLink() : setLink(true))}>{marks.link ? "Unlink" : "Link"}</Button>
      <span className="flex-1" />
      <IconButton icon="trash" size={44} label="Discard draft" onClick={() => void s.discardOpen()} />
      <Menu anchor={aa} open={format} onClose={() => setFormat(false)} label="Formatting" width={240}>
        {MARKS.map(([mark, label]) => (
          <MenuItem key={mark} label={label} selected={marks[mark]} onSelect={() => (setFormat(false), commands.current?.toggle(mark))} />
        ))}
      </Menu>
      <LinkDialog open={link} onClose={() => setLink(false)} onLink={(href) => commands.current?.setLink(href)} />
    </div>
  );
}
