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
}

/** A message under its sender line: its notices, its text and its attachments. */
export function MessageContent({ m, w, imagesShown, onShowImages }: MessageContentProps) {
  return (
    <>
      <Notices m={m} w={w} imagesShown={imagesShown} onShowImages={onShowImages} />
      <MailBody html={w.html} plain={m.plain} images={imagesShown || w.alwaysImages} />
      {m.attachments.map((a, i) => (
        <Attachment key={i} messageId={m.id} index={i} file={a} />
      ))}
    </>
  );
}
