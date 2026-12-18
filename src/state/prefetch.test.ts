import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageDetail, MessageSummary } from "../types";
import { createAppStore } from "./index";
import { opened, prefetch } from "./cache";

afterEach(() => {
  prefetch([]);
  opened.clear();
  vi.restoreAllMocks();
});

// Let all of the immediately resolving mocked loads finish, including serial work.
const drain = () => new Promise<void>((done) => setTimeout(done, 0));
const detail = (id: number) => ({ id, unread: false } as MessageDetail);

it("prepares list neighbours without fetching an entire long conversation", async () => {
  const store = createAppStore();
  const thread = Array.from({ length: 1000 }, (_, id) => ({ id } as MessageSummary));
  const order = [detail(2000), detail(999), detail(2001), detail(2002)];
  const bodies = vi.spyOn(backend, "getMessage").mockImplementation(async (id) => detail(id));
  vi.spyOn(backend, "threadMessages").mockImplementation(async (id) => id === 999 ? thread : []);
  await store.getState().openDetail(999, order[1], order);
  await drain();
  expect(store.getState().thread).toHaveLength(1000);
  expect(bodies).toHaveBeenCalledTimes(4);
  expect(bodies.mock.calls.flat()).toEqual([999, 2001, 2002, 2000]);
  expect(await store.getState().readEarlier(14, () => true)).toEqual(detail(14));
});

it("drops outstanding speculative reads when navigating before the next list loads", async () => {
  const store = createAppStore();
  const bodies = vi.spyOn(backend, "getMessage").mockImplementation(async (id) => detail(id));
  vi.spyOn(backend, "threadMessages").mockResolvedValue([]);
  let finish!: (messages: MessageSummary[]) => void;
  vi.spyOn(backend, "listMessages").mockImplementation(() => new Promise((resolve) => { finish = resolve; }));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  prefetch([1, 2, 3]);
  store.getState().selectFolder(-1);
  await drain();
  finish([]);
  await drain();
  expect(bodies).not.toHaveBeenCalled();
});

it("bounds speculative reads when an entire large list is offered", async () => {
  const bodies = vi.spyOn(backend, "getMessage").mockImplementation(async (id) => detail(id));
  vi.spyOn(backend, "threadMessages").mockResolvedValue([]);
  prefetch(Array.from({ length: 1000 }, (_, i) => i + 1));
  await drain();
  expect(bodies).toHaveBeenCalledTimes(3);
});

it("replaces queued work while a background load is pending, including when that load fails", async () => {
  let reject!: () => void;
  const bodies = vi.spyOn(backend, "getMessage").mockImplementation(async (id) => detail(id))
    .mockImplementationOnce(() => new Promise((_resolve, fail) => { reject = fail; }));
  vi.spyOn(backend, "threadMessages").mockResolvedValue([]);
  prefetch([1, 2, 3]);
  await drain();
  prefetch([4, 5]);
  await drain();
  expect(bodies.mock.calls.flat()).toEqual([1]);
  reject();
  await drain();
  expect(bodies.mock.calls.flat()).toEqual([1, 4, 5]);
});
