import { useRef, useState, type ReactNode, type RefObject } from "react";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import type { EditorCommands, Marks, Toggle } from "../../ui/RichEditor";
import { Divider } from "../../ui/Divider";
import { Pill } from "../../ui/Pill";
import { ToolButton } from "../../ui/ToolButton";
import { TEXT_COLOURS } from "../../lib/textColours";

// The formatting bar under "Aa", as in Gmail: font, size, bold/italic/underline, colour, align,
// lists, indent, quote, and taking formatting away.
const FONTS: [string, string | null][] = [["Sans Serif", null], ["Serif", "Georgia, 'Times New Roman', serif"], ["Fixed width", "ui-monospace, Consolas, monospace"]];
const SIZES: [string, string | null][] = [["Small", "13px"], ["Normal", null], ["Large", "18px"], ["Huge", "24px"]];
const ALIGN: [string, "left" | "center" | "right"][] = [["Left", "left"], ["Centre", "center"], ["Right", "right"]];

type Open = "font" | "size" | "colour" | "align" | null;

function Drop({ label, anchor, onClick, children }: { label: string; anchor: RefObject<HTMLSpanElement | null>; onClick: () => void; children: ReactNode }) {
  return (
    <span ref={anchor} className="flex">
      <ToolButton label={label} chevron onClick={onClick}>{children}</ToolButton>
    </span>
  );
}

const Sep = () => <span className="mx-1 flex h-5" aria-hidden="true"><Divider vertical /></span>;

export function FormatBar({ marks, commands }: { marks: Marks; commands: RefObject<EditorCommands | null> }) {
  const [open, setOpen] = useState<Open>(null);
  const [font, setFont] = useState("Sans Serif");
  const refs = { font: useRef<HTMLSpanElement>(null), size: useRef<HTMLSpanElement>(null), colour: useRef<HTMLSpanElement>(null), align: useRef<HTMLSpanElement>(null) };
  const c = () => commands.current;
  const toggle = (mark: Toggle, label: string, icon: Parameters<typeof IconButton>[0]["icon"]) => <IconButton icon={icon} label={label} pressed={marks[mark]} onClick={() => c()?.toggle(mark)} />;
  const menu = (which: Exclude<Open, null>, label: string, items: [string, string | null][], run: (name: string, v: string | null) => void) => (
    <Menu anchor={refs[which]} open={open === which} onClose={() => setOpen(null)} label={label} width={200} placement="top-start">
      {items.map(([name, v]) => <MenuItem key={name} label={name} onSelect={() => (setOpen(null), run(name, v))} />)}
    </Menu>
  );
  return (
    <Pill tone="subtle" role="toolbar" label="Formatting">
      <Drop label="Font" anchor={refs.font} onClick={() => setOpen("font")}><span className="w-[84px] truncate">{font}</span></Drop>
      <Drop label="Size" anchor={refs.size} onClick={() => setOpen("size")}><Icon name="text-size" size={18} /></Drop>
      <Sep />
      {toggle("bold", "Bold", "bold")}
      {toggle("italic", "Italic", "italic")}
      {toggle("underline", "Underline", "underline")}
      <Drop label="Text colour" anchor={refs.colour} onClick={() => setOpen("colour")}><Icon name="text-color" size={18} /></Drop>
      <Sep />
      <Drop label="Align" anchor={refs.align} onClick={() => setOpen("align")}><Icon name="align-left" size={18} /></Drop>
      {toggle("orderedList", "Numbered list", "list-numbers")}
      {toggle("bulletList", "Bulleted list", "list")}
      <IconButton icon="indent-decrease" label="Indent less" onClick={() => c()?.indent(false)} />
      <IconButton icon="indent-increase" label="Indent more" onClick={() => c()?.indent(true)} />
      {toggle("blockquote", "Quote", "quote")}
      <Sep />
      <IconButton icon="clear-formatting" label="Remove formatting" onClick={() => c()?.clear()} />
      {menu("font", "Font", FONTS, (name, v) => (setFont(name), c()?.style("fontFamily", v)))}
      {menu("size", "Size", SIZES, (_, v) => c()?.style("fontSize", v))}
      {menu("colour", "Text colour", TEXT_COLOURS, (_, v) => c()?.style("color", v))}
      {menu("align", "Align", ALIGN.map(([n, v]) => [n, v]), (_, v) => c()?.align(v as "left" | "center" | "right"))}
    </Pill>
  );
}
