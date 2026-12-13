import { useApp } from "../../state";
import type { MessageDetail } from "../../types";
import { AttachmentCard, type FileKind } from "../../ui/AttachmentCard";
import { shownHere } from "./FileViewer";
import { useFileActions } from "./useFileActions";

const kindOf = (name: string): FileKind => (/\.pdf$/i.test(name) ? "pdf" : /\.(png|jpe?g|gif|webp|heic)$/i.test(name) ? "image" : /\.(docx?|odt|pages|txt|md)$/i.test(name) ? "document" : "other");
const sizeOf = (bytes: number) => (bytes >= 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`);

interface AttachmentProps {
  messageId: number;
  /** Its position in the message, by which the engine finds it. */
  index: number;
  file: MessageDetail["attachments"][number];
}

/** An attached file. Getting it from the mail server can take a moment, so the card says what it is doing. */
export function Attachment({ messageId, index, file }: AttachmentProps) {
  const attached = { messageId, index, name: file.name };
  const view = useApp((s) => s.viewFile);
  const { doing, open, save } = useFileActions(attached);
  return (
    <AttachmentCard
      filename={file.name} detail={doing ?? sizeOf(file.size)} kind={kindOf(file.name)} busy={doing !== null}
      onOpen={shownHere(file.name) ? () => view(attached) : open} onSave={save}
    />
  );
}
