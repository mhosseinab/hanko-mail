import type { MessageDetail } from "../../types";
import { Attachment } from "./Attachment";
import { MailBody } from "./MailBody";
import { Notices } from "./Notices";
import type { Warnings } from "./warnings";

interface MessageContentProps {
  m: MessageDetail;
  w: Warnings;
  /** The reader asked to see this message's images. */
  imagesShown: boolean;
  onShowImages: () => void;
  /** A translation shown in place of the message's text, as plain text. */
  translated?: string;
}

/** A message under its sender line: its notices, its attachments and its text. */
export function MessageContent({ m, w, imagesShown, onShowImages, translated }: MessageContentProps) {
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
      <MailBody html={translated === undefined ? w.html : null} plain={translated ?? m.plain} images={imagesShown || w.alwaysImages} />
    </>
  );
}
