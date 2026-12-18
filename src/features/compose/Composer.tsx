import { useEffect, useRef, useState } from "react";
import { chipLabel, joinRecipients, splitRecipients, validAddress } from "../../lib/recipients";
import { useApp } from "../../state";
import { AiPrompt } from "../../ui/AiPrompt";
import { Divider } from "../../ui/Divider";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { RecipientField } from "../../ui/RecipientField";
import { NO_MARKS, RichEditor, type EditorCommands, type Marks } from "../../ui/RichEditor";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Draft } from "../../types";
import { ComposerActions, type ComposeTools } from "./ComposerActions";
import { FormatBar } from "./FormatBar";
import { NarrowComposeBar, NarrowComposeTools } from "./NarrowParts";
import { FromRow, SubjectRow } from "./rows";
import { QuotedOriginal } from "./QuotedOriginal";
import { RewriteCard } from "./RewriteCard";
import { FillWarningDialog } from "./TemplateDialogs";
import { AiSurface } from "../../patterns/AiSurface";
import { Menu, MenuItem } from "../../ui/Menu";
import { Pill } from "../../ui/Pill";

// The composer in the main pane: header, From, recipients, Subject, the
// text, the quoted original, the AI instruction and the actions. Saved one second after the last
// change and on close.

const firstName = (entry: string) => chipLabel(entry).split(/\s+/)[0];

function titleOf(d: Draft): string {
  if (d.forwarded || /^fw:/i.test(d.subject)) return "Forward";
  const first = splitRecipients(d.to)[0];
  if (d.isReply) return first ? `Reply to ${firstName(first)}` : "Reply";
  return "New message";
}

/** The presets under the instruction's chevron: name on the card, and what is asked. */
const PRESETS: [string, string][] = [
  ["Polish", "Polish"],
  ["Shorter", "Make this shorter"],
  ["Friendlier", "Make this friendlier"],
  ["More formal", "Make this more formal"],
  ["Fix spelling", "Fix spelling and grammar only"],
];
/** The card's tag for a typed instruction: the preset it is closest to. */
const presetOf = (instruction: string) =>
  /short|brief|concise/i.test(instruction) ? "Shorter" : /friend|warm/i.test(instruction) ? "Friendlier" : /formal/i.test(instruction) ? "More formal" : /spell|grammar|typo/i.test(instruction) ? "Fix spelling" : /^polish$/i.test(instruction.trim()) ? "Polish" : "Your change";
const asHtml = (text: string) =>
  text
    .split(/\n{2,}/)
    .map((p) => `<p>${p.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/\n/g, "<br>")}</p>`)
    .join("");

export function Composer() {
  const s = useApp();
  const narrow = s.narrow;
  const d = s.draft;
  const [presets, setPresets] = useState(false);
  const presetAnchor = useRef<HTMLSpanElement>(null);
  const reviewing = s.rewrite.state !== "none";
  const commands = useRef<EditorCommands | null>(null);
  const [marks, setMarks] = useState<Marks>(NO_MARKS);
  // Gmail's row: Aa shows the formatting bar in place of Help me write; the wand shows or hides it.
  const [tools, setTools] = useState<ComposeTools>({ format: false, help: true, plain: false, spell: true });
  const [promptFocus, setPromptFocus] = useState(0);
  const onTools = (patch: Partial<ComposeTools>) => setTools((t) => ({ ...t, ...patch }));
  const [copies, setCopies] = useState({ cc: false, bcc: false });
  // The composer may unmount during a save, or while another draft opens.
  useEffect(() => () => {
    void s.savePending(s.composeSeq).catch(() => s.showToast("Couldn’t save the draft. Try again before quitting."));
  }, [s.composeSeq]);
  // Left for other mail, sent or closed: a rewrite on its way has no draft to go to.
  useEffect(() => () => void (!useApp.getState().draft && useApp.getState().discardRewrite()), [!d]);
  if (!d) return null;
  // Applying is one step in the editor, so one undo takes it back.
  const use = (text: string) => {
    commands.current?.replaceAll(asHtml(text));
    s.discardRewrite();
    s.showToast("Rewrite applied. Your original is kept.", { label: "Undo", run: () => commands.current?.undo() });
  };

  // From the store, not this render: the editor can report a change in the same moment as another.
  const change = (patch: Partial<Draft>) => {
    const now = useApp.getState().draft;
    if (now) s.touchDraft({ ...now, ...patch });
  };
  const list = (field: "to" | "cc" | "bcc") => (
    <RecipientField
      key={field}
      label={field === "to" ? "To" : field === "cc" ? "Cc" : "Bcc"}
      entries={splitRecipients(d[field])}
      onChange={(e) => change({ [field]: joinRecipients(e) })}
      suggest={s.suggestContacts}
      chip={(e) => ({ label: chipLabel(e), valid: validAddress(e) })}
      split={splitRecipients}
      compact={narrow}
      autoFocus={field === "to" && s.composeFocus && !d.to}
      end={
        field === "to" && (
          <span className="flex items-center gap-3">
            {!copies.cc && !d.cc && <TextButton label="Cc" onClick={() => setCopies((c) => ({ ...c, cc: true }))} />}
            {!copies.bcc && !d.bcc && <TextButton label="Bcc" onClick={() => setCopies((c) => ({ ...c, bcc: true }))} />}
          </span>
        )
      }
    />
  );
  const close = () => {
    if (!s.draftSaved) void s.savePending(s.composeSeq).then((id) => {
      if (id !== undefined) s.showToast("Draft saved", { label: "Open", run: () => s.openDraft(id) });
    }).catch(() => {}); // The unmount handler reports a failed save.
    s.closeCompose();
  };

  return (
    <Surface tone="surface">
      {narrow ? <NarrowComposeBar title={d.isReply ? "Reply" : titleOf(d)} onBack={close} /> : (<>
      <div className="flex h-[60px] shrink-0 items-center gap-3 px-7">
        <h2 className="m-0 flex min-w-0 flex-1"><Text variant="heading" truncate>{titleOf(d)}</Text></h2>
        {s.draftSaved && d.id !== undefined && (
          <span className="flex items-center gap-3" aria-live="polite">
            <Icon name="check" size={14} tone="success" />
            <Text variant="small" tone="secondary">Saved</Text>
          </span>
        )}
        <IconButton icon="arrows-maximize" label={s.composeMax ? "Show the list again" : "Maximise"} pressed={s.composeMax} onClick={s.toggleComposeMax} />
        <IconButton icon="x" label="Close" onClick={close} />
      </div>
      <Divider />
      </>)}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <div className={`flex flex-col ${narrow ? "px-4" : "px-7"}`}>
          <FromRow draft={d} onAccount={(accountId) => change({ accountId })} />
          <Divider />
          {list("to")}
          {(copies.cc || !!d.cc) && (<><Divider />{list("cc")}</>)}
          {(copies.bcc || !!d.bcc) && (<><Divider />{list("bcc")}</>)}
          <Divider />
          <SubjectRow tall={narrow} value={d.subject} onChange={(subject) => change({ subject })} />
          <Divider />
        </div>
        <div className={`flex flex-1 flex-col ${narrow ? "gap-3 px-4 py-5" : "min-h-[514px] gap-5 px-7 pb-6 pt-6"}`}>
          <div className={`relative flex flex-col gap-2 ${reviewing ? "" : "max-w-[780px]"}`}>
            {!d.html && !reviewing && !narrow && s.settings.ai_consent === "yes" && (!tools.help || tools.format) && (
              <span className="pointer-events-none absolute left-0 top-0"><Text variant="body" tone="muted">Press / for Help me write</Text></span>
            )}
            {reviewing && <Text variant="caption" tone="muted">YOUR DRAFT</Text>}
            <RichEditor
              muted={reviewing}
              key={s.composeSeq}
              initial={d.html}
              label="Message text"
              autoFocus={s.composeFocus && !!d.to}
              onChange={(html) => change({ html })}
              onEditor={(c) => (commands.current = c)}
              onMarks={setMarks}
              onSlash={narrow || s.settings.ai_consent !== "yes" ? undefined : () => (onTools({ help: true, format: false }), setPromptFocus((n) => n + 1))}
              onOtherFiles={(files) => s.showToast(`${files.length === 1 ? files[0].name : `${files.length} files`}: use the paperclip to attach files. Dropping into the text adds pictures.`)}
            />
          </div>
          <RewriteCard onUse={use} />
          {d.quote && !reviewing && (
            <QuotedOriginal
              folded={narrow}
              from={d.quoteFrom ?? ""}
              html={d.quote}
              onEdit={() => {
                const quoted = `${d.quoteFrom ? `<p>${d.quoteFrom.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</p>` : ""}${d.quote}`;
                change({ quote: "", quoteFrom: undefined });
                commands.current?.append(quoted);
              }}
            />
          )}
          {d.attachments.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {d.attachments.map((path) => (
                <span key={path} className="flex items-center gap-1">
                  <Text variant="small" tone="secondary">{path.split(/[\\/]/).pop()}</Text>
                  <IconButton icon="x" size={24} label={`Remove ${path.split(/[\\/]/).pop()}`} onClick={() => change({ attachments: d.attachments.filter((p) => p !== path) })} />
                </span>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className={`flex shrink-0 flex-col ${narrow ? "px-4" : "gap-[42px] px-7 pb-7 pt-3"}`}>
        {tools.format && !narrow ? (
          <FormatBar marks={marks} commands={commands} />
        ) : !tools.help && !narrow ? null : s.settings.ai_consent !== "yes" ? (
          <AiSurface icon="wand" title="AI off" radius={10} action={{ label: "Set up AI", onClick: () => s.setDialog("settings", "ai") }} />
        ) : (
        <span className="flex items-center gap-3">
        <span ref={presetAnchor} className="flex min-w-0 flex-1">
          <AiPrompt
            key={`${s.composeSeq}-${s.rewrite.state === "none" ? s.aiNote : s.rewrite.instruction}-${promptFocus}`}
            autoFocus={promptFocus > 0}
            placeholder="Describe your change…"
            preset="Polish"
            value={s.rewrite.state === "none" ? s.aiNote : s.rewrite.instruction === "Polish" ? "" : s.rewrite.instruction}
            radius={10}
            disabled={s.rewrite.state === "running"}
            onSubmit={(instruction) => void s.startRewrite(instruction, presetOf(instruction))}
            onPresets={() => setPresets(true)}
          />
        </span>
        {!narrow && (
          <Pill tone="ai" tall>
            <IconButton icon="arrow-back-up" label="Back a step" disabled={!marks.canUndo} onClick={() => commands.current?.undo()} />
            <IconButton icon="arrow-forward-up" label="Forward a step" disabled={!marks.canRedo} onClick={() => commands.current?.redo()} />
          </Pill>
        )}
        </span>
        )}
        <Menu anchor={presetAnchor} open={presets} onClose={() => setPresets(false)} label="Changes" width={260} placement="bottom-end">
          {PRESETS.map(([name, instruction]) => (
            <MenuItem key={name} icon="wand" label={name} onSelect={() => (setPresets(false), void s.startRewrite(instruction, name))} />
          ))}
        </Menu>
        {!narrow && <ComposerActions draft={d} marks={marks} commands={commands} tools={tools} onTools={onTools} />}
      </div>
      {/* The narrow frame leaves 101 under the tools. */}
      {narrow && <div className="flex shrink-0 flex-col pb-[101px]"><NarrowComposeTools draft={d} marks={marks} commands={commands} /></div>}
      {/* After the dialog has closed and given the keyboard back to Send. */}
      <FillWarningDialog onBack={() => setTimeout(() => commands.current?.firstFill())} />
    </Surface>
  );
}

