import { FOCUS } from "./Button";
import { IconText } from "./IconText";
import { Tag } from "./Tag";

// Messages in one outlined group ("Ask/Message row"), each opening its own. A message an answer
// cites has its number.
export interface SourceItem {
  id: number;
  index?: number;
  title: string;
  /** "Lena Meyer · Today 10:24" */
  metadata: string;
  /** The attached file it was read in. */
  file?: string;
  onOpen: () => void;
}

export function SourceList({ label, items }: { label: string; items: SourceItem[] }) {
  return (
    <ul aria-label={label} className="m-0 flex w-full list-none flex-col divide-y divide-border overflow-hidden rounded-4 border border-border bg-surface p-0">
      {items.map((m) => (
        <li key={m.id}>
          <button type="button" onClick={m.onOpen} className={`flex min-h-11 w-full cursor-pointer items-start gap-2 p-3 text-left -outline-offset-2! hover:bg-subtle ${FOCUS}`}>
            {m.index !== undefined && <span className="flex min-w-6"><Tag tone="brand">{m.index}</Tag></span>}
            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="break-words text-label text-primary">{m.title}</span>
              <span className="truncate text-small text-secondary">{m.metadata}</span>
              {m.file && <IconText icon="paperclip" text={m.file} />}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
