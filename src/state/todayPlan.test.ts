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

it("only asks for priorities on consent, with no private plan or earlier questions", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue(new Error("offline"));
  const report = vi.fn();
  store.setState({ settings: { ai_consent: "no" } });
  store.getState().suggestPriorities(report);
  store.setState({ settings: { ai_consent: "yes", ai_ask: "off" } });
  store.getState().suggestPriorities(report);
  store.setState({ settings: { ai_consent: "yes", ai_server: "http://localhost", ai_model: " " } });
  store.getState().suggestPriorities(report);
  expect(ask).not.toHaveBeenCalled();
  store.setState({ settings: { ai_consent: "yes", ai_server: "http://localhost", ai_model: "local", today_plan: "private meeting notes" }, messageId: 7 });
  store.getState().suggestPriorities(report);
  const [prompt, id, earlier] = ask.mock.calls[0];
  expect(prompt).not.toContain("private meeting notes");
  expect([id, earlier]).toEqual([null, []]);
  await vi.waitFor(() => expect(report).toHaveBeenCalledWith(expect.objectContaining({ failed: "offline" })));
});

it("stops a priority request and drops an answer that arrives after closing Today", async () => {
  const store = createAppStore();
  store.setState({ settings: { ai_consent: "yes", ai_server: "http://localhost", ai_model: "local" } });
  const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue(new Error("late failure"));
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  const report = vi.fn();
  const cancel = store.getState().suggestPriorities(report);
  cancel();
  await vi.waitFor(() => expect(stop).toHaveBeenCalledWith(ask.mock.calls[0][3]));
  expect(report).not.toHaveBeenCalled();
});
