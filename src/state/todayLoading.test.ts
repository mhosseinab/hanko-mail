import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { sourceKey } from "../lib/dayPlan";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

it("does not fetch an ordinary folder or prefetch bodies when navigating to Today", async () => {
  const store = createAppStore();
  const list = vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  const pins = vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  store.getState().selectFolder(-13);
  await store.getState().reloadList(true);
  expect(list).not.toHaveBeenCalled();
  expect(pins).not.toHaveBeenCalled();
});

it("shares an in-flight load, inbox page and conversation across Today sections", async () => {
  const store = createAppStore();
  const [m] = await backend.listMessages(-1, true, 1, 0, "your_move");
  const source = sourceKey(m);
  const plan = { tasks: [{ id: "1", title: "Follow up", source, day: "2025-01-01", done: false }],
    actions: {}, review: { at: m.date - 1, events: {}, waiting: [source] } };
  store.setState({ settings: { today_plan: JSON.stringify(plan) }, deadlines: { [m.id]: m.date } });
  const list = vi.spyOn(backend, "listMessages").mockImplementation(async (id, focused) => id === -1 && !focused ? [m] : []);
  const ids = vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  const thread = vi.spyOn(backend, "threadMessages").mockResolvedValue([m]);
  const events = vi.spyOn(backend, "listEvents").mockResolvedValue([]);
  await Promise.all([store.getState().loadToday(), store.getState().loadToday()]);
  expect(events).toHaveBeenCalledTimes(1);
  expect(thread).toHaveBeenCalledTimes(1);
  expect(list.mock.calls.filter(([id, focused]) => id === -1 && !focused)).toHaveLength(1);
  expect(ids.mock.calls.map(([id]) => id)).not.toContain(-3);
  expect(store.getState().today?.due[0].subject).toBe(m.subject);
  expect(store.getState().today?.recent).toEqual([m]);
  expect(store.getState().today?.local).toEqual([m]);
});

it("keeps the previous complete data on a failed refresh and retries", async () => {
  const store = createAppStore();
  await store.getState().loadToday();
  const first = store.getState().today;
  vi.spyOn(backend, "listMessageIds").mockRejectedValueOnce(new Error("offline"));
  await store.getState().loadToday();
  expect(store.getState().today).toBe(first);
  expect(store.getState().todayError).toBe(true);
  await store.getState().loadToday();
  expect(store.getState().todayError).toBe(false);
});

it("a late refresh cannot overwrite newer reminders or keep the page busy", async () => {
  const store = createAppStore();
  let unblock!: () => void;
  vi.spyOn(backend, "listEvents").mockImplementationOnce(() => new Promise(resolve => { unblock = () => resolve([]); }));
  const old = store.getState().loadToday();
  store.setState({ followUp: { id: 2, value: null } });
  const current = store.getState().loadToday();
  expect(current).not.toBe(old);
  await current;
  const fresh = store.getState().today;
  expect(store.getState().todayLoading).toBe(false);
  unblock();
  await old;
  expect(store.getState().today).toBe(fresh);
});

it("shows the quiet pile without waiting for unrelated deadline conversations", async () => {
  const store = createAppStore();
  store.setState({ deadlines: { 42: 123 } });
  let finish!: () => void;
  vi.spyOn(backend, "threadMessages").mockImplementation(() => new Promise(resolve => { finish = () => resolve([]); }));
  const load = store.getState().loadToday();
  try {
    await vi.waitFor(() => expect(store.getState().todayReady).toContain("reading"), {timeout: 300});
    expect(store.getState().todayReady).not.toContain("agenda");
  } finally {
    finish();
    await load;
  }
});

it("does not list ids to count a quiet pile that fits entirely in its preview", async () => {
  const store = createAppStore();
  vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  const ids = vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  await store.getState().loadToday();
  expect(ids.mock.calls.map(([id]) => id)).not.toContain(-14);
  expect(ids.mock.calls.map(([id]) => id)).not.toContain(-15);
});
