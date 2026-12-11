import { useEffect, useRef, useState } from "react";
import { chipLabel, joinRecipients, splitRecipients, validAddress } from "../../lib/recipients";
import { useApp } from "../../state";
import { AiPrompt } from "../../ui/AiPrompt";
import { Divider } from "../../ui/Divider";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { RecipientField } from "../../ui/RecipientField";
import { RichEditor, type EditorCommands, type Marks } from "../../ui/RichEditor";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import type { Draft } from "../../types";
import { ComposerActions } from "./ComposerActions";
import { NarrowComposeBar, NarrowComposeTools } from "./NarrowParts";
import { FromRow, SubjectRow } from "./rows";
import { QuotedOriginal } from "./QuotedOriginal";
import { RewriteCard } from "./RewriteCard";
import { AiSurface } from "../../patterns/AiSurface";
import { Menu, MenuItem } from "../../ui/Menu";

// The composer (plan D03, Figma 10:771) in the main pane: header, From, recipients, Subject, the
// text, the quoted original, the AI instruction and the actions. Saved one second after the last
// change and on close.

const COMPOSE_NODES = {
  root: "10:771", header: "10:772", title: "10:773", savedIcon: "10:775", saved: "10:778", maximise: "10:779", close: "10:790",
  from: "10:797", recipients: "10:807", subject: "10:819", draft: "10:823", text: "10:824", ai: "10:826",
  send: "10:845", later: "10:854", aa: "10:858", attach: "10:859", link: "10:863", clock: "10:869", hint: "10:875", trash: "10:876",
};

const firstName = (entry: string) => chipLabel(entry).split(/\s+/)[0];

function titleOf(d: Draft): string {
  if (d.forwarded || /^fw:/i.test(d.subject)) return "Forward";
  const first = splitRecipients(d.to)[0];
  if (d.isReply) return first ? `Reply to ${firstName(first)}` : "Reply";
  return "New message";
}

/** The ids of the rewrite frames (D04 10:884, D04b 18:2161) for the parts they name. */
const FRAME_NODES: Record<ComposeFrame, Partial<Record<"original" | "card" | "ai" | "quote" | "split" | "send" | "toast", string>>> = {
  compose: {},
  rewrite: { original: "10:1217", card: "10:1220", ai: "10:1255" },
  applied: { quote: "49:4336", split: "49:4349", toast: "36:3621" },
};
export type ComposeFrame = "compose" | "rewrite" | "applied";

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

/** The narrow frame R04's ids. */
const NARROW = { bar: "15:1963", envelope: "15:1981", inset: "18:2143", ai: "15:2007", tools: "15:2019" };

export function Composer({ nodes = false, frame = "compose", narrowNodes = false }: { nodes?: boolean; frame?: ComposeFrame; narrowNodes?: boolean }) {
  const s = useApp();
  const narrow = s.narrow;
  const nn = narrowNodes ? NARROW : undefined;
  const d = s.draft;
  const n = nodes ? COMPOSE_NODES : undefined;
  const f = nodes ? FRAME_NODES[frame] : {};
  const [presets, setPresets] = useState(false);
  const presetAnchor = useRef<HTMLSpanElement>(null);
  const reviewing = s.rewrite.state !== "none";
  const commands = useRef<EditorCommands | null>(null);
  const [marks, setMarks] = useState<Marks>({ bold: false, italic: false, underline: false, bulletList: false, orderedList: false, link: false });
  const [copies, setCopies] = useState({ cc: false, bcc: false });
  const latest = useRef(d);
  latest.current = d;
  // Saved on close as well: leaving the composer never loses a change.
  useEffect(() => () => void (latest.current && !useApp.getState().draftSaved && useApp.getState().saveDraft(latest.current)), [s.composeSeq]);
  if (!d) return null;
  // Applying is one step in the editor, so one undo takes it back.
  const use = (text: string) => {
    commands.current?.replaceAll(asHtml(text));
    s.discardRewrite();
    s.showToast("Rewrite applied. Your original is kept.", { label: "Undo", run: () => commands.current?.undo() }, undefined, f.toast);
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
      node={field === "to" ? n?.recipients : undefined}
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
    if (!s.draftSaved) void s.saveDraft(d).then((id) => s.showToast("Draft saved", { label: "Open", run: () => s.openDraft(id) }));
    s.closeCompose();
  };

  return (
    <Surface tone="surface" node={n?.root}>
      {narrow ? <NarrowComposeBar title={d.isReply ? "Reply" : titleOf(d)} onBack={close} node={nn?.bar} /> : (<>
      <div data-node={n?.header} className="flex h-[60px] shrink-0 items-center gap-3 px-7">
        <h2 className="m-0 flex min-w-0 flex-1"><Text variant="heading" truncate node={n?.title}>{titleOf(d)}</Text></h2>
        {s.draftSaved && d.id !== undefined && (
          <span className="flex items-center gap-3" aria-live="polite">
            <Icon name="check" size={14} tone="success" node={n?.savedIcon} />
            <Text variant="small" tone="secondary" node={n?.saved}>Saved</Text>
          </span>
        )}
        <IconButton icon="arrows-maximize" label={s.composeMax ? "Show the list again" : "Maximise"} pressed={s.composeMax} onClick={s.toggleComposeMax} node={n?.maximise} />
        <IconButton icon="x" label="Close" onClick={close} node={n?.close} />
      </div>
      <Divider />
      </>)}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <div data-node={nn?.envelope} className={`flex flex-col ${narrow ? "px-4" : "px-7"}`}>
          <FromRow draft={d} onAccount={(accountId) => change({ accountId })} node={n?.from} />
          <Divider />
          {list("to")}
          {(copies.cc || !!d.cc) && (<><Divider />{list("cc")}</>)}
          {(copies.bcc || !!d.bcc) && (<><Divider />{list("bcc")}</>)}
          <Divider />
          <SubjectRow tall={narrow} value={d.subject} onChange={(subject) => change({ subject })} node={n?.subject} />
          <Divider />
        </div>
        <div data-node={n?.draft} className={`flex flex-1 flex-col ${narrow ? "gap-3 px-4 py-5" : "min-h-[514px] gap-5 px-7 pb-6 pt-6"}`}>
          <div data-node={f.original} className={`flex flex-col gap-2 ${reviewing ? "" : "max-w-[780px]"}`}>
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
              onOtherFiles={(files) => s.showToast(`${files.length === 1 ? files[0].name : `${files.length} files`}: use the paperclip to attach files. Dropping into the text adds pictures.`)}
              node={n?.text}
            />
          </div>
          <RewriteCard onUse={use} node={f.card} />
          {d.quote && !reviewing && (
            <QuotedOriginal
              folded={narrow}
              node={f.quote}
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
      <div data-node={nn?.inset} className={`flex shrink-0 flex-col ${narrow ? "px-4" : "gap-[42px] px-7 pb-7 pt-3"}`}>
        {s.settings.ai_consent !== "yes" ? (
          <AiSurface icon="wand" title="AI off" radius={10} action={{ label: "Set up AI", onClick: () => s.setDialog("settings", "ai") }} />
        ) : (
        <span ref={presetAnchor} className="flex">
          <AiPrompt
            key={`${s.composeSeq}-${s.rewrite.state === "none" ? "" : s.rewrite.instruction}`}
            placeholder="Describe your change…"
            preset="Polish"
            value={s.rewrite.state === "none" || s.rewrite.instruction === "Polish" ? "" : s.rewrite.instruction}
            radius={10}
            disabled={s.rewrite.state === "running"}
            onSubmit={(instruction) => void s.startRewrite(instruction, presetOf(instruction))}
            onPresets={() => setPresets(true)}
            node={nn?.ai ?? f.ai ?? n?.ai}
          />
        </span>
        )}
        <Menu anchor={presetAnchor} open={presets} onClose={() => setPresets(false)} label="Changes" width={260}>
          {PRESETS.map(([name, instruction]) => (
            <MenuItem key={name} icon="wand" label={name} onSelect={() => (setPresets(false), void s.startRewrite(instruction, name))} />
          ))}
        </Menu>
        {!narrow && <ComposerActions draft={d} marks={marks} commands={commands} nodes={{ ...n, send: f.send ?? n?.send }} split={f.split} />}
      </div>
      {/* The narrow frame leaves 101 under the tools (R04, 15:2019 ends at 743 of 844). */}
      {narrow && <div className="flex shrink-0 flex-col pb-[101px]"><NarrowComposeTools draft={d} marks={marks} commands={commands} node={nn?.tools} /></div>}
    </Surface>
  );
}

