import { useRef, useState, type RefObject } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import type { EditorCommands, Marks } from "../../ui/RichEditor";
import { SplitButton } from "../../ui/SplitButton";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Draft } from "../../types";
import { SnoozeMenu } from "../actions/SnoozeMenu";
import { LinkDialog } from "./LinkDialog";

// The composer's last row: Send with "Send later", Aa (formatting), attach,
// Link, schedule, the key hint and discard.

const MARKS: [keyof Marks & ("bold" | "italic" | "underline" | "bulletList" | "orderedList"), string][] = [
  ["bold", "Bold"],
  ["italic", "Italic"],
  ["underline", "Underline"],
  ["bulletList", "Bulleted list"],
  ["orderedList", "Numbered list"],
];
const mac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

export function ComposerActions({ draft, marks, commands }: { draft: Draft; marks: Marks; commands: RefObject<EditorCommands | null> }) {
  const s = useApp();
  const [menu, setMenu] = useState<"later" | "format" | null>(null);
  const [link, setLink] = useState(false);
  const later = useRef<HTMLSpanElement>(null);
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
    <div className="flex h-10 items-center gap-3">
      <span ref={later} className="flex">
        <SplitButton label="Send" icon="send" onClick={() => void s.sendOpen()} onMenu={() => setMenu("later")} menuLabel="Send later" />
      </span>
      <span ref={aa} className="flex">
        <TextButtonAa onClick={() => setMenu("format")} />
      </span>
      <IconButton icon="paperclip" label="Attach files" onClick={() => void attach()} />
      <Button variant="subtle" size={32} width={56} onClick={() => (marks.link ? commands.current?.unsetLink() : setLink(true))}>{marks.link ? "Unlink" : "Link"}</Button>
      <IconButton icon="clock" label="Send later" onClick={() => setMenu("later")} />
      <span className="flex-1" />
      <Text variant="small" tone="muted">{mac ? "⌘ + Enter to send" : "Ctrl + Enter to send"}</Text>
      <IconButton icon="trash" label="Discard draft" onClick={() => void s.discardOpen()} />
      <SnoozeMenu anchor={later} open={menu === "later"} onClose={() => setMenu(null)} onSnooze={(at) => void s.sendOpen(at)} title="Send later" verb="Schedule" />
      <Menu anchor={aa} open={menu === "format"} onClose={() => setMenu(null)} label="Formatting" width={240}>
        {MARKS.map(([mark, label]) => (
          <MenuItem key={mark} label={label} selected={marks[mark]} onSelect={() => (setMenu(null), commands.current?.toggle(mark))} />
        ))}
      </Menu>
      <LinkDialog open={link} onClose={() => setLink(false)} onLink={(href) => commands.current?.setLink(href)} />
    </div>
  );
}

/** "Aa": the formatting popover's button, heading-size letters. */
function TextButtonAa({ onClick }: { onClick: () => void }) {
  return <TextButton label="Aa" big title="Formatting" onClick={onClick} />;
}
