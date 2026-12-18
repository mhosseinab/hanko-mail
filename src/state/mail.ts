// The open folder, its filter and pages of messages, and the open message with its conversation.
import { backend, errorText } from "../backend";
import type { MessageSummary } from "../types";
import type { ListOnly } from "../backend";
import { answeredBy } from "./ai";
import { currentFolder } from "./accounts";
import { drawnRows } from "./listOrder";
import { labelled, mailPages, searchPages } from "./mailPages";
import { load, opened, prefetch, PREFETCH_LIMIT } from "./cache";
import { noFilters } from "./search";
import type { Slice } from "./types";

/** Messages per page of a list. */
export const PAGE = 50;
/** list_messages caps one response at 500, even when refreshing a longer list. */
const MAX_PAGE = 500;

import type { MailSlice } from "./mailTypes";
export type { MailSlice } from "./mailTypes";

export const selectItems = (s: MailSlice) => s.items;
export const selectPinned = (s: MailSlice) => s.pinned;
export const selectDetail = (s: MailSlice) => s.detail;
export const selectThread = (s: MailSlice) => s.thread;

export const createMail: Slice<MailSlice> = (set, get) => {
  // Only the latest request of each kind may write its result.
  let listRequest = 0;
  let detailRequest = 0;
  const pages = mailPages();
  let pagingPaused = false;
  let waitingJump: ((sameList: boolean) => void) | undefined;
  const resumeJump = (sameList: boolean) => {
    waitingJump?.(sameList);
    waitingJump = undefined;
  };
  /** What the list asks for: the Focused / Other tab of an inbox (when that is on), and the filter. */
  const narrowed = (): [boolean | null, ListOnly | null] => {
    const s = get();
    const split = !s.narrow && s.settings.focused_inbox === "on" && currentFolder(s)?.role === "inbox";
    return [split ? s.tab === "focused" : null, s.only === "all" || (s.narrow && s.only !== "unread") ? null : s.only];
  };
  const page = async (folderId: number, limit: number, offset: number) => {
    const [focused, only] = narrowed();
    const { sort, sortBy } = get();
    const request = listRequest;
    const rows: MessageSummary[] = [];
    let next: number | undefined;
    let revision: number | undefined;
    while (rows.length < limit && request === listRequest) {
      const size = Math.min(MAX_PAGE, limit - rows.length);
      // Remember the next raw row even when this page has no label matches.
      const batch = await backend.listMessages(folderId, focused, size, offset + rows.length, only, sort, sortBy, true);
      if ((revision !== undefined && revision !== batch.revision) || (next !== undefined && next !== batch[0]?.id)) throw new Error("Mail changed while refreshing. Please retry.");
      revision = batch.revision;
      next = batch[size]?.id;
      rows.push(...batch.slice(0, size));
      if (batch.length < size) break;
    }
    return { rows, next, revision };
  };
  let expectedNext: number | undefined;
  let revision: number | undefined;
  const search = async (request: number, depth: number) => {
    const { query, filters } = get();
    const result = await searchPages(query, filters, depth, () => request === listRequest);
    if (request === listRequest) set({ ...result, pinned: [], listStatus: "ready" });
  };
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
    listStatus: "ready",
    detail: null,
    detailError: null,
    thread: [],
    reloadList: async (keepLength) => {
      const request = ++listRequest;
      const { query, answer, hasMore } = get();
      if (get().narrow && get().only !== "unread" && get().only !== "all") set({ only: "all", selected: [] });
      if (!keepLength) prefetch([]);
      // Paging from the old rows would cancel the reload and discard new mail and pins.
      const folder = currentFolder(get());
      pagingPaused = keepLength && !!folder && folder.id !== -13 && !query.trim() && (hasMore || pagingPaused);
      if (!pagingPaused) resumeJump(false);
      set({ hasMore: false, listStatus: "loading", groupMail: {} });
      // An answered question lists the messages the answer came from.
      const answered = answer?.question === query.trim() ? answeredBy(answer) : null;
      if (answered) return set({ listStatus: "ready", items: answered, pinned: [], hasMore: false });
      if (query.trim()) {
        await search(request, keepLength ? get().items.length : 0).catch(e => {
          if (request !== listRequest) return;
          // Retry rebuilds the entire prefix, even if a revision changed mid-refresh.
          set({ listStatus: "pageFailed", hasMore: true, ...(!keepLength && { items: [], pinned: [] }) });
          get().showToast(errorText(e));
        });
        return;
      }
      if (!folder || folder.id === -13) {
        set({ items: [], pinned: [], hasMore: false, listStatus: "ready" });
        return;
      }
      const [focused, only] = narrowed();
      const limit = keepLength ? Math.max(PAGE, pages.count(get())) : PAGE;
      try {
        const pins = backend.listPinned(folder.id, focused, only).catch(() => {
          if (request === listRequest) get().showToast("Pinned mail is shown by date until the next refresh.");
          return [];
        });
        const [{ rows: loaded, next, revision: version }, pinned] = await Promise.all([page(folder.id, limit, 0), pins]);
        if (request !== listRequest) return;
        const items = pages.replace(get(), loaded, get().messageId);
        revision = version;
        expectedNext = next;
        set({ listStatus: "ready", items, pinned: labelled(pinned, get().label), hasMore: loaded.length === limit });
        prefetch([...get().pinned.slice(0, PREFETCH_LIMIT), ...items.slice(0, PREFETCH_LIMIT)].map((m) => m.id));
      } catch (error) {
        if (request === listRequest) set({ hasMore: pagingPaused, listStatus: "failed" });
        if (keepLength) throw error;
      } finally {
        if (request === listRequest) {
          pagingPaused = false;
          resumeJump(true);
        }
      }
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
      resumeJump(false);
      for (;;) {
        if (pagingPaused) {
          const sameList = await new Promise<boolean>(resolve => { waitingJump = resolve; });
          if (!sameList) return false;
          continue;
        }
        const id = pick(get().items);
        if (id !== null) return (set({ jump: { id, n: (get().jump?.n ?? 0) + 1 } }), true);
        if (!get().hasMore) return false;
        const before = pages.count(get());
        await get().loadMore();
        if (!pagingPaused && pages.count(get()) === before) return false;
      }
    },
    setTab: (tab) => {
      set({ tab, items: [], pinned: [], selected: [] });
      void get().reloadList(false);
    },
    loadMore: async () => {
      const { hasMore, query } = get();
      const folder = currentFolder(get());
      if (!hasMore) return;
      const request = ++listRequest;
      try {
        if (query.trim()) return await search(request, get().items.length + 300);
        if (!folder) return;
        const offset = pages.count(get());
        const more = await page(folder.id, PAGE, offset);
        if (request !== listRequest) return;
        // A deletion and a reorder can cancel at the boundary. Without a database
        // revision (sample mail), rebuild the prefix on lookahead pages.
        const restart = more.revision !== revision || (expectedNext !== undefined &&
          (revision === undefined || expectedNext !== more.rows[0]?.id));
        const batch = restart ? await page(folder.id, offset + PAGE, 0) : more;
        if (request !== listRequest) return;
        revision = batch.revision;
        expectedNext = batch.next;
        const items = restart ? pages.replace(get(), batch.rows, get().messageId) : pages.append(get(), batch.rows);
        set({ items, listStatus: "ready", hasMore: batch.rows.length === (restart ? offset + PAGE : PAGE) });
      } catch {
        if (request === listRequest) set({ listStatus: "pageFailed" });
      }
    },
    prefetch: (id) => prefetch([id]),

    openDetail: async (id, row, order) => {
      const request = ++detailRequest;
      prefetch([]);
      const gone = pages.release(id);
      if (gone !== null) set((s) => ({ items: s.items.filter((m) => m.id !== gone) }));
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
      const label = get().label;
      const ids = await backend.listMessageIds(folder.id, focused, only);
      return label ? (await backend.messageMetadata(ids)).filter(r => r[3].includes(label)).map(r => r[0]) : ids;
    },
    selectWholeFolder: async () => set({ selected: await get().folderIds() }),

    clearDetail: () => {
      detailRequest++;
      prefetch([]);
      set({ detail: null, detailError: null, thread: [] });
    },

    patchMessage: (id, change) => {
      const apply = <T extends MessageSummary>(m: T): T => (m.id === id ? { ...m, ...change } : m);
      set((s) => ({ groupMail: {}, items: s.items.map(apply), pinned: s.pinned.map(apply), detail: s.detail && apply(s.detail) }));
    },

    visibleMessages: () => drawnRows(get()).map((r) => r.message),
  };
};
