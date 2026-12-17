import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { sourceKey } from "../lib/dayPlan";
import { createAppStore } from "./index";

afterEach(() => vi.restoreAllMocks());

it("keeps a task linked to archived mail and reports a later incoming reply", async () => {
  const store = createAppStore();
  const [m] = await backend.listMessages(-1, true, 1, 0, "your_move");
  const source = sourceKey(m);
  const review = { at: m.date, events: {}, waiting: [source] };
  const plan = { tasks: [{ id: "1", title: "Check terms", source, day: "2025-01-01", done: false }], actions: {}, review };
  store.setState({ settings: { today_plan: JSON.stringify(plan) } });
  vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  vi.spyOn(backend, "threadMessages").mockResolvedValue([m, { ...m, id: 501, date: m.date + 2 }]);
  await store.getState().loadToday();
  expect(store.getState().today?.linked[0]?.id).toBe(m.id);
  expect(store.getState().today?.replies[0]?.id).toBe(501);
});

it("keeps mail readable when the calendar fails", async () => {
  vi.spyOn(backend, "listEvents").mockRejectedValue(new Error("offline"));
  const store = createAppStore();
  await store.getState().loadToday();
  expect(store.getState().today?.unavailable).toBe(true);
  expect(store.getState().today?.yourMove.length).toBeGreaterThan(0);
});

it("blocks a session send after the conversation changes", async () => {
  const store = createAppStore();
  const [m] = await backend.listMessages(-1, true, 1, 0, "your_move");
  vi.spyOn(backend, "threadMessages").mockResolvedValue([m, { ...m, id: 501, date: m.date + 2 }]);
  const send = vi.spyOn(backend, "sendMessage");
  expect(await store.getState().replyInSession(m, "A reply")).toBe(false);
  expect(send).not.toHaveBeenCalled();
});
