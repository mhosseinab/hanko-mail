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

// The composer's last row (10:845 … 10:876): Send with "Send later", Aa (formatting), attach,
// Link, schedule, the key hint and discard.

type Nodes = Partial<Record<"send" | "later" | "aa" | "attach" | "link" | "clock" | "hint" | "trash", string>>;
const MARKS: [keyof Marks & ("bold" | "italic" | "underline" | "bulletList" | "orderedList"), string][] = [
  ["bold", "Bold"],
  ["italic", "Italic"],
  ["underline", "Underline"],
  ["bulletList", "Bulleted list"],
  ["orderedList", "Numbered list"],
];
const mac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

export function ComposerActions({ draft, marks, commands, nodes = {}, split }: { draft: Draft; marks: Marks; commands: RefObject<EditorCommands | null>; nodes?: Nodes; split?: string }) {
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
        <SplitButton label="Send" icon="send" onClick={() => void s.sendOpen()} onMenu={() => setMenu("later")} menuLabel="Send later" parts={{ main: nodes.send, menu: nodes.later }} node={split} />
      </span>
      <span ref={aa} className="flex">
        <TextButtonAa onClick={() => setMenu("format")} node={nodes.aa} />
      </span>
      <IconButton icon="paperclip" label="Attach files" onClick={() => void attach()} node={nodes.attach} />
      <Button variant="subtle" size={32} width={56} onClick={() => (marks.link ? commands.current?.unsetLink() : setLink(true))} node={nodes.link}>{marks.link ? "Unlink" : "Link"}</Button>
      <IconButton icon="clock" label="Send later" onClick={() => setMenu("later")} node={nodes.clock} />
      <span className="flex-1" />
      <Text variant="small" tone="muted" node={nodes.hint}>{mac ? "⌘ + Enter to send" : "Ctrl + Enter to send"}</Text>
      <IconButton icon="trash" label="Discard draft" onClick={() => void s.discardOpen()} node={nodes.trash} />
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

/** "Aa": the formatting popover's button (10:858), heading-size letters. */
function TextButtonAa({ onClick, node }: { onClick: () => void; node?: string }) {
  return <TextButton label="Aa" big title="Formatting" onClick={onClick} node={node} />;
}
