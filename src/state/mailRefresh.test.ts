import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { ALL_INBOXES, createAppStore, PAGE } from "./index";

afterEach(() => vi.restoreAllMocks());

const rows = Array.from({ length: PAGE * 2 }, (_, id) => ({ id, date: 1000 - id } as MessageSummary));

it("replaces a retained row when new mail pushes the open message onto page two", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, items: rows.slice(1, PAGE + 1), messageId: rows[PAGE].id, hasMore: true });
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => rows.slice(offset, offset + limit));
  await store.getState().reloadList(true);
  await store.getState().loadMore();
  expect(store.getState().items.map(m => m.id)).toEqual(rows.map(m => m.id));
});

it("keeps the open notification without skipping the first message of the next page", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, settings: { kind_views: "off" } });
  vi.spyOn(backend, "setSetting").mockResolvedValue();
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  const list = vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => {
    const inbox = store.getState().settings.kind_views === "on" ? rows.slice(1) : rows;
    return inbox.slice(offset, offset + limit);
  });
  await store.getState().reloadList(false);
  store.setState({ messageId: rows[0].id });
  await store.getState().setSetting("kind_views", "on");
  expect(store.getState().items).toHaveLength(PAGE + 1);
  await store.getState().loadMore();
  expect(list.mock.calls.at(-1)?.[3]).toBe(PAGE);
  expect(store.getState().items).toEqual(rows);
});

it("waits for a background refresh before jumping to a date on the next page", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, items: rows.slice(0, PAGE), hasMore: true });
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  const list = vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => rows.slice(offset, offset + limit));
  const refreshing = store.getState().reloadList(true);
  const target = rows[PAGE + 12];
  const jump = store.getState().jumpTo(items => items.find(m => m.date <= target.date)?.id ?? null);
  expect(list).toHaveBeenCalledTimes(1);
  await refreshing;
  expect(await jump).toBe(true);
  expect(store.getState().jump?.id).toBe(target.id);
  expect(list.mock.calls.map(call => call[3])).toEqual([0, PAGE]);
});

it("cancels a waiting jump when the reader switches folders", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, items: rows.slice(0, PAGE), hasMore: true });
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  vi.spyOn(backend, "listMessages").mockResolvedValue(rows.slice(PAGE));
  const refreshing = store.getState().reloadList(true);
  const jump = store.getState().jumpTo(items => items.find(m => m.id === PAGE)?.id ?? null);
  store.getState().selectFolder(-2);
  await refreshing;
  expect(await jump).toBe(false);
  expect(store.getState().jump).toBeNull();
});

it("resumes paging if a second refresh replaces the first and then fails", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, hasMore: true });
  vi.spyOn(backend, "listMessages").mockResolvedValueOnce([]).mockRejectedValueOnce(new Error("Refresh failed"));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);

  const first = store.getState().reloadList(true);
  await expect(store.getState().reloadList(true)).rejects.toThrow("Refresh failed");
  await first;
  expect(store.getState().hasMore).toBe(true);
});

it("keeps new mail and pins when the list reaches the end during a background refresh", async () => {
  const store = createAppStore();
  const messages = Array.from({ length: PAGE + 1 }, (_, id) => ({ id } as MessageSummary));
  const pins = [{ id: 1234 } as MessageSummary];
  vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => messages.slice(offset, offset + limit));
  vi.spyOn(backend, "listPinned").mockResolvedValue(pins);
  store.setState({ folderId: ALL_INBOXES, items: messages.slice(1), hasMore: true });

  const refresh = store.getState().reloadList(true);
  await store.getState().loadMore();
  await refresh;
  expect(store.getState().items[0]).toEqual(messages[0]);
  expect(store.getState().pinned).toEqual(pins);

  await store.getState().loadMore();
  expect(store.getState().items).toEqual(messages);
  expect(store.getState().hasMore).toBe(false);
});

it("keeps pagination available if a background refresh fails", async () => {
  const store = createAppStore();
  store.setState({ folderId: ALL_INBOXES, hasMore: true });
  vi.spyOn(backend, "listMessages").mockRejectedValueOnce(new Error("Refresh failed"));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);

  await expect(store.getState().reloadList(true)).rejects.toThrow("Refresh failed");
  expect(store.getState().hasMore).toBe(true);
});
