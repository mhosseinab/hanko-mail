import type { MessageDetail } from "../../types";
import { Attachment } from "./Attachment";
import { MailBody } from "./MailBody";
import { Notices } from "./Notices";
import { useCleanHtml, type Warnings } from "./warnings";

interface MessageContentProps {
  m: MessageDetail;
  w: Warnings;
  /** The reader asked to see this message's images. */
  imagesShown: boolean;
  onShowImages: () => void;
  /** A translation shown in place of the message's text: in HTML when it kept the formatting, else as plain text. */
  translated?: { text: string; html: string | null; dir: "rtl" | "ltr" };
}

/** A message under its sender line: its notices, its attachments and its text. */
export function MessageContent({ m, w, imagesShown, onShowImages, translated }: MessageContentProps) {
  // A formatted translation is cleaned as the message is, so it brings back no tracker.
  const { cleaned } = useCleanHtml(translated?.html ?? null);
  return (
    <>
      <Notices m={m} w={w} imagesShown={imagesShown} onShowImages={onShowImages} />
      {m.attachments.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {m.attachments.map((a, i) => (
            <Attachment key={i} messageId={m.id} index={i} file={a} />
          ))}
        </div>
      )}
      <MailBody html={translated ? (cleaned?.html ?? null) : w.html} plain={translated?.text ?? m.plain} images={imagesShown || w.alwaysImages} dir={translated?.dir} />
    </>
  );
}
