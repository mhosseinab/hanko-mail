import type { ReactNode } from "react";
import { Checkbox } from "../ui/Checkbox";
import { Count } from "../ui/Count";
import { IconButton } from "../ui/IconButton";
import { Tabs } from "../ui/Tabs";
import { TextButton } from "../ui/TextButton";

/** The top of a list (Figma 7:329): title, count and menu; then select-all, filters and the sort. */
interface ListHeaderProps<F extends string> {
  title: string;
  count?: number;
  onMenu?: () => void;
  filters: { value: F; label: string }[];
  filter: F;
  onFilter: (f: F) => void;
  /** "Newest" */
  sort?: { label: string; onClick: () => void };
  /** Select every message of the list. */
  selectAll?: { checked: boolean; mixed?: boolean; onChange: (all: boolean) => void };
  /** Extra controls after the title (rarely). */
  children?: ReactNode;
  node?: string;
  /** The narrow window's row (15:1737): the filters and a note such as "12 unread", no title. */
  narrow?: { note: string };
  parts?: { title?: string; filters?: string; tabs?: Partial<Record<F, string>> };
}

export function ListHeader<F extends string>({ title, count, onMenu, filters, filter, onFilter, sort, selectAll, node, parts = {}, narrow }: ListHeaderProps<F>) {
  if (narrow)
    return (
      <div data-node={node} className="flex h-11 w-full shrink-0 items-center gap-2 px-4 py-1">
        <Tabs look="filter" label="Show" tabs={filters.map((f) => ({ ...f, node: parts.tabs?.[f.value] }))} value={filter} onChange={onFilter} />
        <span className="flex-1" />
        <span className="text-small text-secondary">{narrow.note}</span>
      </div>
    );
  return (
    <div data-node={node} className="flex w-full flex-col gap-2 px-4 pb-5 pt-4">
      <div data-node={parts.title} className="flex h-7 items-center gap-2">
        <h2 className="m-0 truncate text-heading text-primary">{title}</h2>
        {count !== undefined && count > 0 && <Count value={count} />}
        <span className="flex-1" />
        {onMenu && <IconButton icon="dots" label={`${title} actions`} onClick={onMenu} />}
      </div>
      <div data-node={parts.filters} className="flex h-8 items-center gap-2">
        {selectAll && <Checkbox label="Select all" checked={selectAll.checked} mixed={selectAll.mixed} onChange={selectAll.onChange} />}
        <Tabs look="filter" label="Show" tabs={filters.map((f) => ({ ...f, node: parts.tabs?.[f.value] }))} value={filter} onChange={onFilter} />
        <span className="flex-1" />
        {sort && <TextButton label={sort.label} iconEnd="chevron-down" onClick={sort.onClick} />}
      </div>
    </div>
  );
}
