import { FOCUS } from "./Button";

// A file of a message (Figma "Attachment" 5:172): bordered, radius 8, padding 12, a 32×36 type badge.
export type FileKind = "pdf" | "image" | "document" | "other";
const kinds: Record<FileKind, [string, string]> = {
  pdf: ["bg-danger-bg text-danger", "PDF"],
  image: ["bg-success-bg text-success", "IMG"],
  document: ["bg-soft text-brand-text", "DOC"],
  other: ["bg-subtle text-secondary", "FILE"],
};

interface AttachmentCardProps {
  filename: string;
  /** "248 KB · Download" */
  detail: string;
  kind: FileKind;
  onOpen: () => void;
  node?: string;
}

export function AttachmentCard({ filename, detail, kind, onOpen, node }: AttachmentCardProps) {
  const [tint, label] = kinds[kind];
  return (
    <button data-node={node} type="button" onClick={onOpen} className={`flex w-[270px] cursor-pointer items-center gap-3 rounded-3 border border-border bg-surface p-3 text-left hover:bg-subtle ${FOCUS}`}>
      <span className={`flex h-9 w-8 shrink-0 items-center justify-center rounded-2 text-caption ${tint}`}>{label}</span>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-label text-primary">{filename}</span>
        <span className="truncate text-small text-secondary">{detail}</span>
      </span>
    </button>
  );
}
