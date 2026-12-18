import { useState } from "react";
import { SuggestedReply } from "./SuggestedReply";
import { ScreeningView } from "./ScreeningView";
import { longTime } from "../../lib/dates";
import { DeadlineNotice } from "./DeadlineNotice";
import { FollowUpNotice } from "./FollowUpNotice";
import { ConversationHeader } from "../../patterns/ConversationHeader";
import { EmptyReading } from "./EmptyReading";
import { timeOf } from "../mail-list/rows";
import { PaneToolbar } from "../../patterns/PaneToolbar";
import { SenderLine } from "../../patterns/SenderLine";
import { OUTBOX, placeInGroup, senderMail, useApp } from "../../state";
import { IconText } from "../../ui/IconText";
import { SenderGroup } from "./SenderGroup";
import { OutboxPane } from "../outbox/OutboxPane";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { Surface } from "../../ui/Surface";
import { ExpandBar } from "../../ui/ExpandBar";
import { Stack } from "../../ui/Stack";
import { Text } from "../../ui/Text";
import { initialsOf } from "../mail-list/rows";
import { TextButton } from "../../ui/TextButton";
import { detailsOf } from "./details";
import { EarlierMessage } from "./EarlierMessage";
import { MessageContent } from "./MessageContent";
import { SummarizeButton, SummaryBar } from "./SummaryBar";
import { TranslateBar, useTranslated } from "./TranslateBar";
import { TranslateButton } from "./TranslateButton";
import { WorkSign } from "../folders/WorkSign";
import { MessageActions } from "../actions/MessageActions";
import { useWarnings } from "./warnings";
import type { MessageDetail } from "../../types";

// The reading pane: toolbar, then the conversation, padding 32/24, gap 20.

const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

export function ReadingPane() {
  const s = useApp();
  const m = s.detail;
  const [earlierOpen, setEarlierOpen] = useState(false);
  /** The message whose images the reader asked to see: for that message only. */
  const [imagesFor, setImagesFor] = useState<number | null>(null);
  if (s.folderId === OUTBOX && s.outboxOpen !== null) return <OutboxPane />;
  // A sender group's row or header lists their mail (frames 7c, 7d).
  const group = s.senderKey && !m && s.messageId !== null ? senderMail(s, s.messageId, s.senderKey) : null;
  if (group) return <SenderGroup mail={group} />;
  if (!m) {
    if (s.detailError) return <Text tone="danger">{s.detailError}</Text>;
    if (s.messageId !== null) return null; // loading: the cached copy usually shows at once
    return <EmptyReading />;
  }
  return <Pane m={m} earlierOpen={earlierOpen} setEarlierOpen={setEarlierOpen} imagesFor={imagesFor} setImagesFor={setImagesFor} />;
}

interface PaneProps {
  m: MessageDetail;
  earlierOpen: boolean;
  setEarlierOpen: (open: boolean) => void;
  imagesFor: number | null;
  setImagesFor: (id: number) => void;
}

function Pane({ m, earlierOpen, setEarlierOpen, imagesFor, setImagesFor }: PaneProps) {
  const s = useApp();
  const w = useWarnings(m);
  const order = s.visibleMessages();
  const at = order.findIndex((x) => x.id === m.id);
  // "Show messages as conversations" off: each message on its own.
  const earlier = s.settings.conversations === "off" ? [] : s.thread.filter((t) => t.id !== m.id && t.date < m.date);
  const account = s.accounts.find((a) => a.id === m.accountId);
  const folder = s.folders.find((f) => f.id === m.folderId);
  const narrow = s.narrow;
  // A first-time sender in the Screener: the decision first, and no reply buttons. Search results
  // come from every folder, so a search opened from the Screener reads as usual.
  const screening = s.folderId === -12 && !s.query.trim();
  // A message opened in its sender group says where it is there (frames 7e, 7f).
  const place = placeInGroup(s);
  const warned = w.reasons.length > 0;
  const translated = useTranslated(m.id);
  return (
    <div className="flex size-full flex-col">
      {narrow ? (
        <PaneToolbar onBack={s.closeMessage}>
          <WorkSign />
          <MessageActions m={m} narrow />
        </PaneToolbar>
      ) : (
        <>
          <PaneToolbar position={at >= 0 ? `${at + 1} of ${order.length}` : undefined} onPrevious={() => s.step(-1)} onNext={() => s.step(1)}>
            <MessageActions m={m} />
          </PaneToolbar>
          <Divider />
        </>
      )}
      <div className="min-h-0 flex-1">
      {/* Keyed by message, so each one opens at its top. */}
      <Surface key={m.id} tone="surface" scroll focusable label="Conversation">
      <div className={narrow ? "p-4" : "px-8 py-6"}>
        {screening ? <ScreeningView m={m} w={w} /> : (
        <Stack gap={narrow ? 3 : 5}>
          {place && <IconText icon="stack-2" text={place} truncate />}
          <ConversationHeader narrow={narrow} subject={m.subject || "(no subject)"} tags={[...(folder && !narrow ? [{ label: folder.name, tone: "neutral" as const }] : []), ...m.categories.map((c) => ({ label: c, tone: "brand" as const }))]} count={s.thread.length > 1 ? `${s.thread.length} messages` : narrow ? "1 message" : undefined} />
          <DeadlineNotice id={m.id} />
          <FollowUpNotice m={m} />
          <SummaryBar messageId={m.id} warned={w.reasons.length > 0} narrow={narrow} chip={!narrow} />
          {narrow && <TranslateButton messageId={m.id} warned={warned} narrow />}
          <TranslateBar messageId={m.id} warned={warned} />
          {earlier.length > 0 && (
            <ExpandBar label={`${earlier.length} earlier message${earlier.length > 1 ? "s" : ""}`} detail={[...new Set(earlier.map((t) => firstName(t.fromName)))].join(", ")} expanded={earlierOpen} onToggle={() => setEarlierOpen(!earlierOpen)} compact={narrow} />
          )}
          {earlierOpen && earlier.map((t) => <EarlierMessage key={t.id} t={t} narrow={narrow} />)}
          <SenderLine initials={initialsOf(m.fromName || m.fromAddress)} name={m.fromName || m.fromAddress} detail={`to me${account ? ` · ${account.name}` : ""}`} time={narrow ? timeOf(m, new Date()) : longTime(new Date(m.date * 1000), new Date())} flagged={narrow ? undefined : m.flagged} onFlag={narrow ? undefined : () => void s.setFlags(m.id, { flagged: !m.flagged })} compact={narrow} details={detailsOf(m, account?.authServer)} nameExtra={!narrow && m.unsubscribe && <TextButton label="Unsubscribe" link onClick={() => void s.unsubscribe()} />} actions={!narrow && <><TranslateButton messageId={m.id} warned={warned} /><SummarizeButton messageId={m.id} warned={warned} /></>} />
          <MessageContent m={m} w={w} imagesShown={imagesFor === m.id} onShowImages={() => setImagesFor(m.id)} translated={translated} />
          <SuggestedReply m={m} />
          {!narrow && (
            <div className="flex gap-2">
              <Button variant="neutral" iconStart="arrow-left" onClick={() => s.openReply(false)}>Reply</Button>
              <Button variant="subtle" onClick={() => s.openReply(true)}>Reply all</Button>
              <Button variant="subtle" onClick={() => s.forward()}>Forward</Button>
            </div>
          )}
        </Stack>
        )}
      </div>
      </Surface>
      </div>
      {narrow && !screening && (
        <div className="h-20 shrink-0">
          <Surface tone="surface" line="top" direction="row">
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
