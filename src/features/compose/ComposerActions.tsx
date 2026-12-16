import { useRef, useState, type RefObject } from "react";
import { useApp } from "../../state";
import { FilePicker } from "../../ui/FilePicker";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem, MenuSection } from "../../ui/Menu";
import { asDataUrl, type EditorCommands, type Marks } from "../../ui/RichEditor";
import { SplitButton } from "../../ui/SplitButton";
import { Text } from "../../ui/Text";
import { ToolButton } from "../../ui/ToolButton";
import type { Draft } from "../../types";
import { PickDialog, SnoozeMenu } from "../actions/SnoozeMenu";
import { EmojiPicker } from "./EmojiPicker";
import { LinkPopover } from "./LinkPopover";
import { SaveTemplateDialog } from "./TemplateDialogs";
import { Divider } from "../../ui/Divider";
import { fillsLeft } from "../../lib/fills";
import { followUpChip, followUpChoices } from "../../lib/followUp";
import { sendLaterChoices } from "../../lib/snooze";
import { InfoChip } from "../../ui/InfoChip";
import { FillsLeft } from "../../ui/FillChip";

// The composer's last row, as in Gmail: Send with "Send later", then Aa (the formatting bar), the
// wand (Help me write), attach, link, emoji, photo, signature, schedule and more; the key hint
// and discard at the end.

export type ComposeTools = { format: boolean; help: boolean; plain: boolean; spell: boolean };
type Open = "later" | "remind-pick" | "link" | "emoji" | "signature" | "templates" | "save-template" | "more" | null;
const mac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

interface Props {
  draft: Draft;
  marks: Marks;
  commands: RefObject<EditorCommands | null>;
  tools: ComposeTools;
  onTools: (patch: Partial<ComposeTools>) => void;
}

export function ComposerActions({ draft, marks, commands, tools, onTools }: Props) {
  const s = useApp();
  const [open, setOpen] = useState<Open>(null);
  const [selected, setSelected] = useState("");
  const refs = { later: useRef<HTMLSpanElement>(null), link: useRef<HTMLSpanElement>(null), emoji: useRef<HTMLSpanElement>(null), signature: useRef<HTMLSpanElement>(null), templates: useRef<HTMLSpanElement>(null), more: useRef<HTMLSpanElement>(null) };
  const photo = useRef<HTMLInputElement>(null);
  const close = () => setOpen(null);
  const attach = async () => {
    try {
      const files = await s.pickFiles();
      if (files.length) s.touchDraft({ ...draft, attachments: [...draft.attachments, ...files.filter((f) => !draft.attachments.includes(f))] });
    } catch (e) {
      s.showToast(String(e));
    }
  };
  const defaults = s.signatureDefaults.find((x) => x.accountId === draft.accountId);
  const signature = draft.signatureId !== undefined ? draft.signatureId : ((draft.isReply ? defaults?.replyId : defaults?.newId) ?? null);
  const sign = (signatureId: number | null) => (close(), s.touchDraft({ ...(useApp.getState().draft ?? draft), signatureId }));
  const remind = (followUpAt: number | undefined) => s.touchDraft({ ...(useApp.getState().draft ?? draft), followUpAt });
  const at = (name: Exclude<Open, null | "save-template" | "remind-pick">, icon: Parameters<typeof IconButton>[0]["icon"], label: string, onClick = () => setOpen(name)) => (
    <span ref={refs[name]} className="flex"><IconButton icon={icon} label={label} pressed={open === name} onClick={onClick} /></span>
  );
  return (
    <div className="relative flex h-10 items-center gap-3">
      {/* The reminder floats above the row's end, over the editor's last line (frame 5a). */}
      {draft.followUpAt && (
        <div className="absolute right-0 bottom-full mb-1.5 flex">
          <InfoChip icon="bell-ringing" text={followUpChip(draft.followUpAt, new Date())} removeLabel="Don't remind me" onRemove={() => remind(undefined)} />
        </div>
      )}
      <span className="relative flex">
        <SplitButton label="Send" icon="send" onClick={() => void s.sendChecked()} onMenu={() => setOpen("later")} menuLabel="Send later" />
        {/* Send later opens from the chevron, not the whole button. */}
        <span ref={refs.later} className="pointer-events-none absolute top-0 right-0 h-full w-8" />
      </span>
      <div className="flex items-center gap-1">
        {!tools.plain && (
          <ToolButton label="Formatting options" pressed={tools.format} onClick={() => onTools({ format: !tools.format })}>Aa</ToolButton>
        )}
        <IconButton icon="wand" label="Help me write" pressed={tools.help && !tools.format} onClick={() => onTools({ help: !(tools.help && !tools.format), format: false })} />
        <IconButton icon="paperclip" label="Attach files" onClick={() => void attach()} />
        {marks.link
          ? <IconButton icon="link" label="Remove link" pressed onClick={() => commands.current?.unsetLink()} />
          : at("link", "link", "Insert link", () => (setSelected(commands.current?.selected() ?? ""), setOpen("link")))}
        {at("emoji", "mood-smile", "Insert emoji")}
        <IconButton icon="photo" label="Insert photo" onClick={() => photo.current?.click()} />
        {at("signature", "signature", "Insert signature")}
        {at("templates", "template", "Templates")}
        <IconButton icon="clock" label="Send later" onClick={() => setOpen("later")} />
        {at("more", "dots-vertical", "More options")}
      </div>
      <FilePicker ref={photo} accept="image/*" onFiles={(files) => {
        for (const f of files) void asDataUrl(f).then((src) => commands.current?.insertImage(src));
      }} />
      {fillsLeft(draft.html) > 0 && <FillsLeft count={fillsLeft(draft.html)} />}
      <span className="flex-1" />
      <span className="min-w-0 truncate"><Text variant="small" tone="muted">{mac ? "⌘ + Enter to send" : "Ctrl + Enter to send"}</Text></span>
      <IconButton icon="trash" label="Discard draft" onClick={() => void s.discardOpen()} />
      <SnoozeMenu anchor={refs.later} open={open === "later"} onClose={close} onSnooze={(at) => void s.sendChecked(at)} title="Send later" verb="Schedule" choices={sendLaterChoices(new Date())} width={352} placement="top-start" extra={
        <MenuSection title="Remind me if no reply">
          {followUpChoices(new Date()).map((c) => (
            <MenuItem key={c.key} icon="bell-ringing" label={c.label} hint={c.shown} selected={draft.followUpAt === c.at} onSelect={() => (close(), remind(c.at))} />
          ))}
          <MenuItem icon="plus" label="Pick a date…" onSelect={() => setOpen("remind-pick")} />
        </MenuSection>
      } />
      <PickDialog open={open === "remind-pick"} onClose={close} title="Remind me if no reply" verb="Remind" onPick={remind} />
      <LinkPopover anchor={refs.link} open={open === "link"} onClose={close} selected={selected} onApply={(text, href) => commands.current?.link(text, href)} />
      <EmojiPicker anchor={refs.emoji} open={open === "emoji"} onClose={close} onPick={(e) => commands.current?.insertText(e)} />
      <Menu anchor={refs.signature} open={open === "signature"} onClose={close} label="Signature" width={240} placement="top-start">
        <MenuItem label="No signature" selected={signature === null} onSelect={() => sign(null)} />
        {s.signatures.map((x) => <MenuItem key={x.id} label={x.name} selected={signature === x.id} onSelect={() => sign(x.id)} />)}
      </Menu>
      <Menu anchor={refs.templates} open={open === "templates"} onClose={close} label="Templates" title="Templates" width={338} placement="top-start">
        {s.templates.map((t) => {
          const n = fillsLeft(t.html);
          return <MenuItem key={t.id} icon="template" label={t.name} hint={n ? `${n} fill-in${n === 1 ? "" : "s"}` : undefined} onSelect={() => {
            close();
            if (!draft.subject.trim() && t.subject) s.touchDraft({ ...(useApp.getState().draft ?? draft), subject: t.subject });
            commands.current?.insertHtml(t.html);
          }} />;
        })}
        {s.templates.length > 0 && <Divider />}
        <MenuItem icon="plus" label="Save this message as a template…" onSelect={() => setOpen("save-template")} />
        <MenuItem icon="settings" label="Manage templates…" onSelect={() => (close(), s.setDialog("settings", "signatures"))} />
      </Menu>
      <SaveTemplateDialog draft={draft} open={open === "save-template"} onClose={close} />
      <Menu anchor={refs.more} open={open === "more"} onClose={close} label="More options" width={260} placement="top-end">
        <MenuItem label="Plain text mode" selected={tools.plain} onSelect={() => {
          close();
          if (!tools.plain) commands.current?.clear(true);
          onTools({ plain: !tools.plain, format: false });
        }} />
        <MenuItem label="Check spelling" selected={tools.spell} onSelect={() => (close(), commands.current?.spellcheck(!tools.spell), onTools({ spell: !tools.spell }))} />
        <MenuItem label="Print" onSelect={() => (close(), window.print())} />
      </Menu>
    </div>
  );
}
