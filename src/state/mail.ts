// The open folder, its filter and pages of messages, and the open message with its conversation.
import { backend, errorText } from "../backend";
import type { MessageDetail, MessageSummary } from "../types";
import type { ListOnly, ListSort, ListSortBy } from "../backend";
import { currentFolder } from "./accounts";
import { load, opened, prefetch } from "./cache";
import { noFilters } from "./search";
import type { Only, Slice, Tab } from "./types";

/** Messages per page of a list. */
export const PAGE = 50;
/** How many messages at the top of a list are made ready in advance. */
const PREFETCH_TOP = 12;

// Only the latest request of each kind may write its result.
let listRequest = 0;
let detailRequest = 0;
/** The open message, kept in a filtered list it no longer matches (read under Unread) until another opens. */
let kept: number | null = null;
/** With "After a few seconds", how long a message stays open before it counts as read. */
export const MARK_READ_DELAY_MS = 3000;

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
  /** What the list asks for: the Focused / Other tab of an inbox (when that is on), and the filter. */
  const narrowed = (): [boolean | null, ListOnly | null] => {
    const s = get();
    const split = s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox";
    return [split ? s.tab === "focused" : null, s.only === "all" ? null : s.only];
  };
  const page = (folderId: number, limit: number, offset: number) => {
    const [focused, only] = narrowed();
    return backend.listMessages(folderId, focused, limit, offset, only, get().sort, get().sortBy);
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
      const { query, filters, answer } = get();
      // An answered question lists the messages the answer came from.
      if (answer?.result && answer.question === query.trim()) {
        // Newest first, as any search; the answer keeps its own numbering.
        set({ items: [...answer.result.sources].sort((x, y) => y.date - x.date), pinned: [], hasMore: false });
        return;
      }
      if (query.trim()) {
        const items = await backend.search(query, filters);
        if (request === listRequest) set({ items, pinned: [], hasMore: false });
        return;
      }
      const folder = currentFolder(get());
      if (!folder) {
        set({ items: [], pinned: [], hasMore: false });
        return;
      }
      const [focused] = narrowed();
      const limit = keepLength ? Math.max(PAGE, get().items.length) : PAGE;
      const [loaded, pinned] = await Promise.all([page(folder.id, limit, 0), backend.listPinned(folder.id, focused)]);
      if (request !== listRequest) return;
      // A label narrows the loaded page; the engine has no label query yet [Inferred: enough for the design's labels].
      const { label } = get();
      const fresh = label ? loaded.filter((m) => m.categories.includes(label)) : loaded;
      const items = keepOpen(get().items, fresh, get().messageId);
      set({ items, pinned: label ? pinned.filter((m) => m.categories.includes(label)) : pinned, hasMore: loaded.length === limit });
      prefetch([...pinned, ...items].slice(0, PREFETCH_TOP).map((m) => m.id));
    },

    selectLabel: (label) => {
      get().selectFolder(-1);
      set({ label });
      void get().reloadList(false);
    },

    selectFolder: (folderId) => {
      detailRequest++;
      set({ folderId, outboxOpen: null, label: null, only: "all", messageId: null, selected: [], detail: null, detailError: null, thread: [], query: "", filters: noFilters, draft: null, items: [], pinned: [] });
      void get().reloadList(false);
    },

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
        const before = get().items.length;
        await get().loadMore();
        if (get().items.length === before) return false;
      }
    },

    setTab: (tab) => {
      set({ tab, items: [], pinned: [], selected: [] });
      void get().reloadList(false);
    },

    loadMore: async () => {
      const { items, hasMore, query } = get();
      const folder = currentFolder(get());
      if (!folder || !hasMore || query.trim()) return;
      const request = ++listRequest;
      const more = await page(folder.id, PAGE, items.length);
      if (request === listRequest) set({ items: [...items, ...more], hasMore: more.length === PAGE });
    },

    prefetch: (id) => prefetch([id]),

    openDetail: async (id, row, order) => {
      const request = ++detailRequest;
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
        // The reader usually moves on within the conversation or to a neighbour in the list.
        const at = order.findIndex((m) => m.id === id);
        const neighbours = [order[at + 1], order[at + 2], order[at - 1]].filter(Boolean).map((m) => m.id);
        prefetch([...thread.map((t) => t.id).filter((other) => other !== id), ...neighbours]);
        if (!detail.unread) return;
        const when = get().settings.mark_read ?? "open";
        if (when === "open") await get().setFlags(id, { unread: false });
        // Read only if the reader is still on it.
        if (when === "delay") setTimeout(() => void (get().detail?.id === id && get().setFlags(id, { unread: false })), MARK_READ_DELAY_MS);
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
      set({ detail: null, detailError: null, thread: [] });
    },

    patchMessage: (id, change) => {
      const apply = <T extends MessageSummary>(m: T): T => (m.id === id ? { ...m, ...change } : m);
      set((s) => ({ items: s.items.map(apply), pinned: s.pinned.map(apply), detail: s.detail && apply(s.detail) }));
    },

    visibleMessages: () => {
      const { items, pinned, query, settings } = get();
      return query.trim() || settings.pinned_top === "off" ? items : [...pinned, ...items.filter((m) => !m.pinned)];
    },
  };
};
