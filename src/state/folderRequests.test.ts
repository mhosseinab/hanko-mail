import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";
import type { MessageSummary } from "../types";

afterEach(() => vi.restoreAllMocks());

it("fetches a label once, even when the previous list still had another page", async () => {
  const store = createAppStore();
  store.setState({ folderId: -2, hasMore: true });
  const list = vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  const pinned = vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  store.getState().selectLabel("Work");
  await store.getState().loadMore();
  expect(list).toHaveBeenCalledTimes(1);
  expect(pinned).toHaveBeenCalledTimes(1);
});

it("ignores near-end notifications while the new folder's first page is loading", async () => {
  const store = createAppStore();
  store.setState({ folderId: -2, hasMore: true });
  const list = vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  const pin = { id: 1234 } as MessageSummary;
  vi.spyOn(backend, "listPinned").mockResolvedValue([pin]);
  store.getState().selectFolder(-1);
  await store.getState().loadMore();
  await vi.waitFor(() => expect(store.getState().pinned).toEqual([pin]), { timeout: 100 });
  expect(list).toHaveBeenCalledTimes(1);
});

it("continues after the raw page when only a few messages have the selected label", async () => {
  const store = createAppStore();
  const messages = Array.from({ length: 108 }, (_, id) => ({ id, categories: id === 4 || id === 105 ? ["Work"] : [] } as MessageSummary));
  const list = vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => messages.slice(offset, offset + limit));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  store.setState({ folderId: -1, label: "Work" });
  await store.getState().reloadList(false);
  await store.getState().loadMore();
  await store.getState().loadMore();
  expect(list.mock.calls.map((call) => call[3])).toEqual([0, 50, 100]);
  expect(store.getState().items.map((m) => m.id)).toEqual([4, 105]);
  await store.getState().reloadList(true);
  expect(store.getState().items.map((m) => m.id)).toEqual([4, 105]);
});

it.each([null, "Work"])("refreshes past the 500-row engine limit for label %s", async (label) => {
  const store = createAppStore();
  const messages = Array.from({ length: 562 }, (_, id) => ({ id, categories: id === 4 || id === 549 ? ["Work"] : [] } as MessageSummary));
  const list = vi.spyOn(backend, "listMessages").mockImplementation(async (_folder, _focused, limit, offset) => messages.slice(offset, offset + Math.min(limit, 500)));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  store.setState({ folderId: -1, label });
  await store.getState().reloadList(false);
  for (let i = 0; i < 10; i++) await store.getState().loadMore();
  expect(store.getState().items.at(-1)?.id).toBe(549);
  list.mockClear();
  await store.getState().reloadList(true);
  expect(store.getState().items.at(-1)?.id).toBe(549);
  expect(list.mock.calls.map((call) => [call[2], call[3]])).toEqual([[500, 0], [50, 500]]);
  expect(store.getState().hasMore).toBe(true);
  await store.getState().loadMore();
  expect(list.mock.calls.at(-1)?.[3]).toBe(550);
  expect(store.getState().hasMore).toBe(false);
});

it("does not fetch another batch of a long refresh after switching folders", async () => {
  const store = createAppStore();
  const messages = Array.from({ length: 550 }, (_, id) => ({ id } as MessageSummary));
  const list = vi.spyOn(backend, "listMessages").mockResolvedValue([]).mockResolvedValueOnce(messages.slice(0, 500));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  store.setState({ folderId: -1, items: messages });
  const refreshing = store.getState().reloadList(true);
  store.getState().selectFolder(-2);
  await refreshing;
  expect(list.mock.calls.map((call) => [call[0], call[3]])).toEqual([[-1, 0], [-2, 0]]);
});
