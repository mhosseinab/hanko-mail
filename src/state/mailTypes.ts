import type { MessageDetail, MessageSummary } from "../types";
import type { ListSort, ListSortBy } from "../backend";
import type { Only, Tab } from "./types";

export interface MailSlice {
  folderId: number | null;
  /** A label (colour category) chosen in the navigation: the inboxes, narrowed to it. */
  label: string | null;
  selectLabel: (label: string) => void;
  tab: Tab;
  only: Only;
  /** The order of the list. */
  sort: ListSort;
  setSort: (sort: ListSort) => void;
  /** What the list is sorted by. */
  sortBy: ListSortBy;
  setSortBy: (by: ListSortBy) => void;
  /** The message "Jump to" found; `n` changes on every jump so the list scrolls again. */
  jump: { id: number; n: number } | null;
  /** Load pages until a message matching `pick` is loaded, then scroll to it. False when none. */
  jumpTo: (pick: (items: MessageSummary[]) => number | null) => Promise<boolean>;
  /** The current list: a folder page or search results. */
  items: MessageSummary[];
  pinned: MessageSummary[];
  hasMore: boolean;
  listStatus: "loading" | "ready" | "failed" | "pageFailed";
  detail: MessageDetail | null;
  detailError: string | null;
  /** Other messages in the open message's conversation, oldest first. */
  thread: MessageSummary[];

  selectFolder: (id: number) => void;
  setTab: (tab: Tab) => void;
  setOnly: (only: Only) => void;
  loadMore: () => Promise<void>;
  /** Get a message ready (download its text if needed) so it opens at once when clicked. */
  prefetch: (id: number) => void;
  /** Load the list for the current folder, filter and search. `keepLength` keeps as many rows as are shown. */
  reloadList: (keepLength: boolean) => Promise<void>;
  /** Show a message and its conversation; `row` carries the flags the list has now. */
  openDetail: (id: number, row: MessageSummary | undefined, order: MessageSummary[]) => Promise<void>;
  clearDetail: () => void;
  /** Apply a change to one message everywhere it is shown. */
  patchMessage: (id: number, change: Partial<MessageSummary>) => void;
  /** Tick every message of the folder and filter, not only the loaded page. */
  selectWholeFolder: () => Promise<void>;
  /** Every message id of the folder and filter. */
  folderIds: () => Promise<number[]>;
  /** Messages in the order they appear on screen. */
  visibleMessages: () => MessageSummary[];
}
