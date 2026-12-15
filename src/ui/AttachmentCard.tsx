import { FOCUS } from "./Button";
import { IconButton } from "./IconButton";

// A file of a message ("Attachment"): bordered, radius 8, padding 12, a 32×36 type badge.
// The card opens the file; the arrow at its end saves it.
export type FileKind = "pdf" | "image" | "document" | "other";
const kinds: Record<FileKind, [string, string]> = {
  pdf: ["bg-danger-bg text-danger", "PDF"],
  image: ["bg-success-bg text-success", "IMG"],
  document: ["bg-soft text-brand-text", "DOC"],
  other: ["bg-subtle text-secondary", "FILE"],
};

interface AttachmentCardProps {
  filename: string;
  /** "248 KB", or what is happening to the file: "Opening…" */
  detail: string;
  kind: FileKind;
  /** The file is being opened or saved: another click does nothing. */
  busy: boolean;
  onOpen: () => void;
  onSave: () => void;
}

export function AttachmentCard({ filename, detail, kind, busy, onOpen, onSave }: AttachmentCardProps) {
  const [tint, label] = kinds[kind];
  return (
    <div className="flex w-[320px] max-w-full items-center rounded-3 border border-border bg-surface pr-2">
      <button type="button" aria-busy={busy} onClick={busy ? undefined : onOpen} className={`mr-1 flex min-w-0 flex-1 items-center gap-3 rounded-3 p-3 text-left hover:bg-subtle ${busy ? "cursor-progress" : "cursor-pointer"} ${FOCUS}`}>
        <span className={`flex h-9 w-8 shrink-0 items-center justify-center rounded-2 text-caption ${tint}`}>{label}</span>
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="truncate text-label text-primary">{filename}</span>
          <span className="truncate text-small text-secondary">{detail}</span>
        </span>
      </button>
      <IconButton icon="arrow-down" label={`Save ${filename}`} disabled={busy} onClick={onSave} />
    </div>
  );
}
