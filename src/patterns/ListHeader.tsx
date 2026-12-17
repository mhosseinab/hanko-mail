import type { ReactNode } from "react";
import { Checkbox } from "../ui/Checkbox";
import { IconButton } from "../ui/IconButton";
import { Tabs } from "../ui/Tabs";
import { TextButton } from "../ui/TextButton";

/** The top of a list, one row as in Outlook: select-all, filters, the sort and the menu. */
interface ListHeaderProps<F extends string> {
  title: string;
  count?: number;
  onMenu?: () => void;
  /** Views of the list as tabs (Outbox: All, Not sent; an inbox: Focused, Other). None hides the tabs. */
  filters: { value: F; label: string }[];
  filter: F;
  onFilter: (f: F) => void;
  /** "underline" for Focused | Other. */
  look?: "filter" | "underline";
  /** "Newest" */
  sort?: { label: string; onClick: () => void };
  /** Select every message of the list. */
  selectAll?: { checked: boolean; mixed?: boolean; onChange: (all: boolean) => void };
  /** Controls before the menu (the mail list's Jump to, Filter and Sort). */
  children?: ReactNode;
  /** The narrow window's row: the filters and a note such as "12 unread", no title. */
  narrow?: { note: string };
  /** The name shown after select-all, for a view without tabs (Newsletters, frame 7). */
  showTitle?: boolean;
}

export function ListHeader<F extends string>({ title, count, onMenu, filters, filter, onFilter, look = "filter", sort, selectAll, children, narrow, showTitle }: ListHeaderProps<F>) {
  if (narrow)
    return (
      <div className="flex h-11 w-full shrink-0 items-center gap-2 px-4 py-1">
        <Tabs look="filter" label="Show" tabs={filters} value={filter} onChange={onFilter} />
        <span className="flex-1" />
        <span className="text-small text-secondary">{narrow.note}</span>
      </div>
    );
  // One row, as Outlook: the folder's name and count are already in the sidebar.
  return (
    <div className="flex h-12 w-full shrink-0 items-center gap-2 border-b border-border px-4">
      {!showTitle && <h2 className="sr-only">{count ? `${title}, ${count} unread` : title}</h2>}
      {selectAll && <Checkbox label="Select all" checked={selectAll.checked} mixed={selectAll.mixed} onChange={selectAll.onChange} />}
      {showTitle && <h2 className="ml-1 min-w-0 truncate text-heading text-primary">{title}{count ? <span className="sr-only">, {count} unread</span> : null}</h2>}
      <div className="flex min-w-0 items-center">
        {filters.length > 0 && <Tabs look={look} label="Show" tabs={filters} value={filter} onChange={onFilter} />}
      </div>
      <span className="flex-1" />
      {children}
      {sort && <TextButton label={sort.label} iconEnd="chevron-down" onClick={sort.onClick} />}
      {onMenu && <IconButton icon="dots" label={`${title} actions`} onClick={onMenu} />}
    </div>
  );
}
