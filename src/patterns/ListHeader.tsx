import type { ReactNode } from "react";
import { Checkbox } from "../ui/Checkbox";
import { IconButton } from "../ui/IconButton";
import { Tabs } from "../ui/Tabs";
import { TextButton } from "../ui/TextButton";

/** The top of a list (Figma 7:329), one row as in Outlook: select-all, filters, the sort and the menu. */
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
  // One row, as Outlook: the folder's name and count are already in the sidebar.
  return (
    <div data-node={node} className="flex h-12 w-full shrink-0 items-center gap-2 border-b border-border px-4">
      <h2 data-node={parts.title} className="sr-only">{count ? `${title}, ${count} unread` : title}</h2>
      {selectAll && <Checkbox label="Select all" checked={selectAll.checked} mixed={selectAll.mixed} onChange={selectAll.onChange} />}
      <div data-node={parts.filters} className="flex min-w-0 items-center">
        <Tabs look="filter" label="Show" tabs={filters.map((f) => ({ ...f, node: parts.tabs?.[f.value] }))} value={filter} onChange={onFilter} />
      </div>
      <span className="flex-1" />
      {sort && <TextButton label={sort.label} iconEnd="chevron-down" onClick={sort.onClick} />}
      {onMenu && <IconButton icon="dots" label={`${title} actions`} onClick={onMenu} />}
    </div>
  );
}
