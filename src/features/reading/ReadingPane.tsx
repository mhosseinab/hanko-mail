import { useState } from "react";
import { longTime } from "../../lib/dates";
import { ConversationHeader } from "../../patterns/ConversationHeader";
import { EmptyReading } from "./EmptyReading";
import { timeOf } from "../mail-list/rows";
import { PaneToolbar } from "../../patterns/PaneToolbar";
import { SenderLine } from "../../patterns/SenderLine";
import { OUTBOX, useApp } from "../../state";
import { OutboxPane } from "../outbox/OutboxPane";
import { AttachmentCard, type FileKind } from "../../ui/AttachmentCard";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { Surface } from "../../ui/Surface";
import { ExpandBar } from "../../ui/ExpandBar";
import { Stack } from "../../ui/Stack";
import { Text } from "../../ui/Text";
import { initialsOf } from "../mail-list/rows";
import { MailBody } from "./MailBody";
import { TextButton } from "../../ui/TextButton";
import { detailsOf } from "./details";
import { Notices } from "./Notices";
import { SummarizeButton, SummaryBar } from "./SummaryBar";
import { MessageActions } from "../actions/MessageActions";
import { useWarnings } from "./warnings";
import type { MessageDetail } from "../../types";

// The reading pane (plan D01, Figma 7:427): toolbar, then the conversation, padding 32/24, gap 20.

const kindOf = (name: string): FileKind => (/\.pdf$/i.test(name) ? "pdf" : /\.(png|jpe?g|gif|webp|heic)$/i.test(name) ? "image" : /\.(docx?|odt|pages|txt|md)$/i.test(name) ? "document" : "other");
const sizeOf = (bytes: number) => (bytes >= 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);
const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

type FrameNodes = Record<"toolbar" | "archive" | "trash" | "clock" | "folder" | "dots" | "position" | "previous" | "next" | "title" | "summary" | "earlier" | "sender" | "body" | "attachment" | "reply" | "danger" | "images" | "list" | "footer", string>;
type Frame = "inbox" | "warnings" | "newsletter" | "outbox" | "ask" | "narrow-read" | "narrow-newsletter";
/** The Figma ids of the pane's parts in each frame that draws it (for the visual checks). */
const FRAMES: Record<Frame, Partial<FrameNodes>> = {
  inbox: { toolbar: "7:428", archive: "7:429", trash: "7:435", clock: "7:443", folder: "7:448", dots: "7:452", position: "7:459", previous: "7:460", next: "7:464", title: "7:470", summary: "7:478", earlier: "7:491", sender: "7:498", body: "7:510", attachment: "7:515", reply: "7:521" },
  warnings: { sender: "33:3385", body: "33:3394", danger: "33:3598", images: "33:3615", list: "33:3643" },
  newsletter: { body: "41:3949", images: "41:4045", list: "41:4057" },
  outbox: {},
  ask: { summary: "7:877" },
  "narrow-read": { toolbar: "15:1819", summary: "15:1854", footer: "15:1882" },
  "narrow-newsletter": { images: "43:4587" },
};

export function ReadingPane({ nodes = false, frame = "inbox" }: { nodes?: boolean; frame?: Frame }) {
  const s = useApp();
  const m = s.detail;
  const [earlierOpen, setEarlierOpen] = useState(false);
  /** The message whose images the reader asked to see: for that message only. */
  const [imagesFor, setImagesFor] = useState<number | null>(null);
  const ids = FRAMES[frame];
  const n = (key: keyof FrameNodes) => (nodes ? ids[key] : undefined);
  if (s.folderId === OUTBOX && s.outboxOpen !== null) return <OutboxPane nodes={nodes && frame === "outbox"} />;
  if (!m) {
    if (s.detailError) return <Text tone="danger">{s.detailError}</Text>;
    if (s.messageId !== null) return null; // loading: the cached copy usually shows at once
    return <EmptyReading />;
  }
  return <Pane m={m} n={n} earlierOpen={earlierOpen} setEarlierOpen={setEarlierOpen} imagesFor={imagesFor} setImagesFor={setImagesFor} />;
}

interface PaneProps {
  m: MessageDetail;
  n: (key: keyof FrameNodes) => string | undefined;
  earlierOpen: boolean;
  setEarlierOpen: (open: boolean) => void;
  imagesFor: number | null;
  setImagesFor: (id: number) => void;
}

function Pane({ m, n, earlierOpen, setEarlierOpen, imagesFor, setImagesFor }: PaneProps) {
  const s = useApp();
  const w = useWarnings(m);
  const order = s.visibleMessages();
  const at = order.findIndex((x) => x.id === m.id);
  // "Show messages as conversations" off: each message on its own.
  const earlier = s.settings.conversations === "off" ? [] : s.thread.filter((t) => t.id !== m.id && t.date < m.date);
  const account = s.accounts.find((a) => a.id === m.accountId);
  const folder = s.folders.find((f) => f.id === m.folderId);
  const narrow = s.narrow;
  return (
    <div className="flex size-full flex-col">
      {narrow ? (
        <PaneToolbar node={n("toolbar")} onBack={s.closeMessage}>
          <MessageActions m={m} narrow />
        </PaneToolbar>
      ) : (
        <>
          <PaneToolbar node={n("toolbar")} position={at >= 0 ? `${at + 1} of ${order.length}` : undefined} onPrevious={() => s.step(-1)} onNext={() => s.step(1)} parts={{ position: n("position"), previous: n("previous"), next: n("next") }}>
            <MessageActions m={m} nodes={{ archive: n("archive"), trash: n("trash"), clock: n("clock"), folder: n("folder"), dots: n("dots") }} />
          </PaneToolbar>
          <Divider />
        </>
      )}
      <div className="min-h-0 flex-1">
      <Surface tone="surface" scroll focusable label="Conversation">
      <div className={narrow ? "p-4" : "px-8 py-6"}>
        <Stack gap={narrow ? 3 : 5}>
          <ConversationHeader narrow={narrow} subject={m.subject || "(no subject)"} tags={[...(folder && !narrow ? [{ label: folder.name, tone: "neutral" as const }] : []), ...m.categories.map((c) => ({ label: c, tone: "brand" as const }))]} count={s.thread.length > 1 ? `${s.thread.length} messages` : narrow ? "1 message" : undefined} node={n("title")} />
          <SummaryBar messageId={m.id} warned={w.reasons.length > 0} node={n("summary")} narrow={narrow} chip={!narrow} />
          {earlier.length > 0 && (
            <ExpandBar label={`${earlier.length} earlier message${earlier.length > 1 ? "s" : ""}`} detail={[...new Set(earlier.map((t) => firstName(t.fromName)))].join(", ")} expanded={earlierOpen} onToggle={() => setEarlierOpen(!earlierOpen)} node={n("earlier")} compact={narrow} />
          )}
          {earlierOpen && earlier.map((t) => <SenderLine key={t.id} initials={initialsOf(t.fromName)} name={t.fromName} detail={t.preview} time={longTime(new Date(t.date * 1000), new Date())} />)}
          <SenderLine initials={initialsOf(m.fromName || m.fromAddress)} name={m.fromName || m.fromAddress} detail={`to me${account ? ` · ${account.displayName}` : ""}`} time={narrow ? timeOf(m, new Date()) : longTime(new Date(m.date * 1000), new Date())} flagged={narrow ? undefined : m.flagged} onFlag={narrow ? undefined : () => void s.setFlags(m.id, { flagged: !m.flagged })} node={n("sender")} compact={narrow} details={detailsOf(m, account?.authServer)} nameExtra={!narrow && m.unsubscribe && <TextButton label="Unsubscribe" link onClick={() => void s.unsubscribe()} />} actions={!narrow && <SummarizeButton messageId={m.id} warned={w.reasons.length > 0} />} />
          <Notices m={m} w={w} imagesShown={imagesFor === m.id} onShowImages={() => setImagesFor(m.id)} nodes={{ danger: n("danger"), images: n("images"), list: n("list") }} />
          <MailBody html={w.html} plain={m.plain} images={imagesFor === m.id || w.alwaysImages} node={n("body")} />
          {m.attachments.map((a, i) => (
            <AttachmentCard key={i} filename={a.name} detail={`${sizeOf(a.size)} · Download`} kind={kindOf(a.name)} onOpen={() => void s.showToast(`Opening ${a.name} works in the desktop app.`)} node={i === 0 ? n("attachment") : undefined} />
          ))}
          {!narrow && (
            <div data-node={n("reply")} className="flex gap-2">
              <Button variant="neutral" iconStart="arrow-left" onClick={() => s.openReply(false)}>Reply</Button>
              <Button variant="subtle" onClick={() => s.openReply(true)}>Reply all</Button>
              <Button variant="subtle" onClick={() => s.forward()}>Forward</Button>
            </div>
          )}
        </Stack>
      </div>
      </Surface>
      </div>
      {narrow && (
        <div className="h-20 shrink-0">
          <Surface tone="surface" line="top" direction="row" node={n("footer")}>
            <div className="flex w-full gap-3 px-4 pb-5 pt-4">
              <div className="min-w-0 flex-1"><Button variant="primary" size={44} wide iconStart="arrow-left" onClick={() => s.openReply(false)}>Reply</Button></div>
              <Button size={44} width={106} onClick={() => s.forward()}>Forward</Button>
            </div>
          </Surface>
        </div>
      )}
    </div>
  );
}
