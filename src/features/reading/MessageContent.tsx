import { useApp } from "../../state";
import { AttachmentCard, type FileKind } from "../../ui/AttachmentCard";
import type { MessageDetail } from "../../types";
import { MailBody } from "./MailBody";
import { Notices } from "./Notices";
import type { Warnings } from "./warnings";

const kindOf = (name: string): FileKind => (/\.pdf$/i.test(name) ? "pdf" : /\.(png|jpe?g|gif|webp|heic)$/i.test(name) ? "image" : /\.(docx?|odt|pages|txt|md)$/i.test(name) ? "document" : "other");
const sizeOf = (bytes: number) => (bytes >= 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);

interface MessageContentProps {
  m: MessageDetail;
  w: Warnings;
  /** The reader asked to see this message's images. */
  imagesShown: boolean;
  onShowImages: () => void;
}

/** A message under its sender line: its notices, its text and its attachments. */
export function MessageContent({ m, w, imagesShown, onShowImages }: MessageContentProps) {
  const showToast = useApp((s) => s.showToast);
  return (
    <>
      <Notices m={m} w={w} imagesShown={imagesShown} onShowImages={onShowImages} />
      <MailBody html={w.html} plain={m.plain} images={imagesShown || w.alwaysImages} />
      {m.attachments.map((a, i) => (
        <AttachmentCard key={i} filename={a.name} detail={`${sizeOf(a.size)} · Download`} kind={kindOf(a.name)} onOpen={() => void showToast(`Opening ${a.name} works in the desktop app.`)} />
      ))}
    </>
  );
}
