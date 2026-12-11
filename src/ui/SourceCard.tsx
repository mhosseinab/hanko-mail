import { FOCUS } from "./Button";
import { Tag } from "./Tag";

/** A message an answer cites (Figma "Source card" 5:180): the number, who and when, the subject. */
interface SourceCardProps {
  index: number;
  title: string;
  /** "Lena Meyer · Today, 10:24" */
  metadata: string;
  onOpen: () => void;
  node?: string;
}

export function SourceCard({ index, title, metadata, onOpen, node }: SourceCardProps) {
  return (
    <button data-node={node} type="button" onClick={onOpen} className={`flex min-h-[68px] w-full cursor-pointer items-center gap-3 rounded-3 border border-border bg-surface p-3 text-left hover:bg-subtle ${FOCUS}`}>
      <Tag tone="brand">{index}</Tag>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-small text-secondary">{metadata}</span>
        <span className="truncate text-label text-primary">{title}</span>
      </span>
    </button>
  );
}
