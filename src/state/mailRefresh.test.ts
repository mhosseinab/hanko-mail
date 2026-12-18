import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { ALL_INBOXES, createAppStore, PAGE } from "./index";

afterEach(() => vi.restoreAllMocks());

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
