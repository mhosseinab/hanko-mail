// The open folder, its filter and pages of messages, and the open message with its conversation.
import { backend, errorText } from "../backend";
import type { MessageDetail, MessageSummary } from "../types";
import type { ListOnly, ListSort, ListSortBy } from "../backend";
import { answeredBy } from "./ai";
import { currentFolder } from "./accounts";
import { drawnRows } from "./listOrder";
import { load, opened, prefetch, PREFETCH_LIMIT } from "./cache";
import { noFilters } from "./search";
import type { Only, Slice, Tab } from "./types";

/** Messages per page of a list. */
export const PAGE = 50;
/** list_messages caps one response at 500, even when refreshing a longer list. */
const MAX_PAGE = 500;

// Only the latest request of each kind may write its result.
let listRequest = 0;
let detailRequest = 0;
/** The open message, kept in a filtered list it no longer matches (read under Unread) until another opens. */
let kept: number | null = null;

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

export const selectItems = (s: MailSlice) => s.items;
export const selectPinned = (s: MailSlice) => s.pinned;
export const selectDetail = (s: MailSlice) => s.detail;
export const selectThread = (s: MailSlice) => s.thread;

/** A reload that no longer has the open message keeps its row where it was. */
function keepOpen(before: MessageSummary[], loaded: MessageSummary[], open: number | null): MessageSummary[] {
  // A list that has the open message again (the filter was removed) holds it on its own.
  if (loaded.some((m) => m.id === open)) return (kept = null), loaded;
  const at = before.findIndex((m) => m.id === open);
  if (at < 0) return loaded;
  kept = open;
  return [...loaded.slice(0, at), before[at], ...loaded.slice(at)];
}

export const createMail: Slice<MailSlice> = (set, get) => {
  let pagingPaused = false;
  /** What the list asks for: the Focused / Other tab of an inbox (when that is on), and the filter. */
  const narrowed = (): [boolean | null, ListOnly | null] => {
    const s = get();
    const split = s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox";
    return [split ? s.tab === "focused" : null, s.only === "all" ? null : s.only];
  };
  const page = async (folderId: number, limit: number, offset: number) => {
    const [focused, only] = narrowed();
    const { sort, sortBy } = get();
    const request = listRequest;
    const rows: MessageSummary[] = [];
    while (rows.length < limit && request === listRequest) {
      const size = Math.min(MAX_PAGE, limit - rows.length);
      const batch = await backend.listMessages(folderId, focused, size, offset + rows.length, only, sort, sortBy);
      rows.push(...batch);
      if (batch.length < size) break;
    }
    return rows;
  };
  // Labels filter after paging. Track how many backend rows we consumed, including hidden rows.
  let labelOffset = 0;
  const loadedCount = () => get().label ? labelOffset : get().items.length;
  const labelled = (messages: MessageSummary[], label: string | null) => label ? messages.filter((m) => m.categories.includes(label)) : messages;
  const openFolder = (folderId: number, label: string | null) => {
    detailRequest++;
    set({ folderId, outboxOpen: null, label, only: "all", messageId: null, selected: [], detail: null, detailError: null, thread: [], query: "", filters: noFilters, draft: null, items: [], pinned: [] });
    void get().reloadList(false);
  };

  return {
    folderId: null,
    label: null,
    tab: "focused",
    only: "all",
    sort: "newest",
    sortBy: "date",
    jump: null,
    items: [],
    pinned: [],
    hasMore: false,
    detail: null,
    detailError: null,
    thread: [],
    reloadList: async (keepLength) => {
      const request = ++listRequest;
      const { query, filters, answer, hasMore } = get();
      if (!keepLength) prefetch([]);
      // Paging from the old rows would cancel the reload and discard new mail and pins.
      pagingPaused = keepLength && (hasMore || pagingPaused);
      if (hasMore) set({ hasMore: false });
      // An answered question lists the messages the answer came from.
      const answered = answer?.question === query.trim() ? answeredBy(answer) : null;
      if (answered) return set({ items: answered, pinned: [], hasMore: false });
      if (query.trim()) {
        const items = await backend.search(query, filters);
        if (request === listRequest) set({ items, pinned: [], hasMore: false });
        return;
      }
      const folder = currentFolder(get());
      if (!folder || folder.id === -13) {
        set({ items: [], pinned: [], hasMore: false });
        return;
      }
      const [focused] = narrowed();
      const { label } = get();
      const limit = keepLength ? Math.max(PAGE, loadedCount()) : PAGE;
      const [loaded, pinned] = await Promise.all([page(folder.id, limit, 0), backend.listPinned(folder.id, focused)]).catch((error) => {
        if (pagingPaused && request === listRequest) set({ hasMore: true });
        throw error;
      }).finally(() => { if (request === listRequest) pagingPaused = false; });
      if (request !== listRequest) return;
      labelOffset = loaded.length;
      const items = keepOpen(get().items, labelled(loaded, label), get().messageId);
      set({ items, pinned: labelled(pinned, label), hasMore: loaded.length === limit });
      prefetch([...get().pinned.slice(0, PREFETCH_LIMIT), ...items.slice(0, PREFETCH_LIMIT)].map((m) => m.id));
    },
    selectLabel: (label) => openFolder(-1, label),
    selectFolder: (folderId) => openFolder(folderId, null),
    setOnly: (only) => {
      set({ only, items: [], selected: [] });
      void get().reloadList(false);
    },
    setSort: (sort) => {
      set({ sort, items: [], selected: [] });
      void get().reloadList(false);
    },
    setSortBy: (sortBy) => {
      set({ sortBy, items: [], selected: [] });
      void get().reloadList(false);
    },
    jumpTo: async (pick) => {
      for (;;) {
        const id = pick(get().items);
        if (id !== null) return (set({ jump: { id, n: (get().jump?.n ?? 0) + 1 } }), true);
        if (!get().hasMore) return false;
        const before = loadedCount();
        await get().loadMore();
        if (loadedCount() === before) return false;
      }
    },
    setTab: (tab) => {
      set({ tab, items: [], pinned: [], selected: [] });
      void get().reloadList(false);
    },
    loadMore: async () => {
      const { hasMore, query, label } = get();
      const folder = currentFolder(get());
      if (!folder || !hasMore || query.trim()) return;
      const request = ++listRequest;
      const more = await page(folder.id, PAGE, loadedCount());
      if (request !== listRequest) return;
      labelOffset += more.length;
      set({ items: [...get().items, ...labelled(more, label)], hasMore: more.length === PAGE });
    },
    prefetch: (id) => prefetch([id]),

    openDetail: async (id, row, order) => {
      const request = ++detailRequest;
      prefetch([]);
      if (kept !== null && kept !== id) {
        const gone = kept;
        kept = null;
        set((s) => ({ items: s.items.filter((m) => m.id !== gone) }));
      }
      // A message read before (or made ready in advance) shows at once, with the flags the list has now.
      const ready = opened.get(id);
      // Moving within a conversation keeps its list on screen while the next message loads.
      const sameThread = get().thread.some((t) => t.id === id) ? get().thread : [];
      set({ detail: ready ? { ...ready.detail, ...row } : null, detailError: null, thread: ready?.thread ?? sameThread });
      try {
        const { detail, thread } = await load(id);
        if (request !== detailRequest) return;
        set({ detail, thread });
        // Earlier messages need only their summaries until the reader expands them.
        const at = order.findIndex((m) => m.id === id);
        if (at >= 0) prefetch([order[at + 1], order[at + 2], order[at - 1]].filter(Boolean).map((m) => m.id));
        await get().markOpened(detail, () => get().detail?.id === id);
      } catch (e) {
        if (request === detailRequest) set({ detailError: errorText(e) });
      }
    },

    folderIds: async () => {
      const folder = currentFolder(get());
      if (!folder) return [];
      const [focused, only] = narrowed();
      return backend.listMessageIds(folder.id, focused, only);
    },
    selectWholeFolder: async () => set({ selected: await get().folderIds() }),

    clearDetail: () => {
      detailRequest++;
      prefetch([]);
      set({ detail: null, detailError: null, thread: [] });
    },

    patchMessage: (id, change) => {
      const apply = <T extends MessageSummary>(m: T): T => (m.id === id ? { ...m, ...change } : m);
      set((s) => ({ items: s.items.map(apply), pinned: s.pinned.map(apply), detail: s.detail && apply(s.detail) }));
    },

    visibleMessages: () => drawnRows(get()).map((r) => r.message),
  };
};
