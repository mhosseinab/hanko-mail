import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { AiAnswer, AiPaused } from "../types";
import { createAppStore } from "./index";

const task: AiPaused = {
  token: "prior", question: "Which bills?", messageId: 31,
  earlier: [{ question: "What arrived last week?", sources: [2] }],
  step: { n: 1, token: "prior", tool: "collect", about: "", read: 36, saved: 36, total: 160, done: false },
};
afterEach(() => vi.restoreAllMocks());

it("discards the original checkpoint if Resume fails before the engine claims it", async () => {
  const store = createAppStore();
  let saved = [task];
  vi.spyOn(backend, "aiPaused").mockImplementation(async () => saved);
  vi.spyOn(backend, "aiStop").mockImplementation(async token => { saved = saved.filter(t => t.token !== token); });
  vi.spyOn(backend, "aiAsk").mockRejectedValue("This conversation is no longer there.");
  await store.getState().restoreHanko();
  await store.getState().resumeHanko(store.getState().chat[0].id);
  expect(store.getState().chat[0].failed).toBe("This conversation is no longer there.");
  store.getState().clearChat();
  const reopened = createAppStore();
  await reopened.getState().restoreHanko();
  expect(reopened.getState().chat).toEqual([]);
});

for (const cancel of ["stopHanko", "clearChat"] as const) {
  it(`${cancel} releases both tokens while a restored question is being claimed`, async () => {
    const store = createAppStore();
    vi.spyOn(backend, "aiPaused").mockResolvedValue([task]);
    const stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
    const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue("Stopped.");
    await store.getState().restoreHanko();
    const resuming = store.getState().resumeHanko(store.getState().chat[0].id);
    store.getState()[cancel]();
    expect(stop).toHaveBeenCalledWith(task.token);
    expect(stop).toHaveBeenCalledWith(ask.mock.lastCall![3]);
    await resuming;
    expect(store.getState().chat).toEqual([]);
  });
}

it("restores progress once without sending any mail and resumes only the chosen question", async () => {
  const store = createAppStore();
  vi.spyOn(backend, "aiPaused").mockResolvedValue([task, { ...task, token: "other", question: "What changed?" }]);
  const ask = vi.spyOn(backend, "aiAsk").mockResolvedValue({ text: "Done.", sources: [] } as unknown as AiAnswer);
  await store.getState().restoreHanko();
  await store.getState().restoreHanko();
  expect(ask).not.toHaveBeenCalled();
  expect(store.getState().chat).toHaveLength(2);
  const [first] = store.getState().chat;
  expect(first).toMatchObject({ busy: false, steps: [task.step], checkpoint: { token: "prior" } });
  await store.getState().resumeHanko(first.id);
  expect(ask.mock.lastCall?.slice(0, 3)).toEqual([task.question, task.messageId, task.earlier]);
  expect(ask.mock.lastCall?.slice(5)).toEqual(["prior", true]);
  expect(store.getState().chat[0].checkpoint).toBeUndefined();
  expect(store.getState().chat[1].checkpoint?.token).toBe("other");
});

it("keeps interrupted work out of unrelated questions and discards individual tasks", async () => {
  const store = createAppStore();
  vi.spyOn(backend, "aiPaused").mockResolvedValue([task]);
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  const ask = vi.spyOn(backend, "aiAsk").mockResolvedValue({ text: "Done.", sources: [] } as unknown as AiAnswer);
  await store.getState().restoreHanko();
  await store.getState().askHanko("What's new?");
  expect(ask.mock.lastCall?.[2]).toEqual([]);
  await store.getState().discardHanko(store.getState().chat[0].id);
  expect(stop).toHaveBeenCalledWith("prior");
  expect(store.getState().chat.map(t => t.question)).toEqual(["What's new?"]);
});

it("clearing the chat during startup cannot resurrect earlier work", async () => {
  const store = createAppStore();
  vi.spyOn(backend, "aiPaused").mockResolvedValue([task]);
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  const loading = store.getState().restoreHanko();
  store.getState().clearChat();
  await loading;
  expect(stop).toHaveBeenCalledWith("prior");
  expect(store.getState().chat).toEqual([]);
});

it("removing a recovered turn on Stop leaves no empty card", async () => {
  const store = createAppStore();
  vi.spyOn(backend, "aiPaused").mockResolvedValue([task]);
  vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  vi.spyOn(backend, "aiAsk").mockResolvedValue({ text: "Done.", sources: [] } as unknown as AiAnswer);
  await store.getState().restoreHanko();
  const resuming = store.getState().resumeHanko(store.getState().chat[0].id);
  store.getState().stopHanko();
  await resuming;
  expect(store.getState().chat).toEqual([]);
});

it("notifies without revealing a saved question and opens it without sending", async () => {
  const store = createAppStore();
  store.setState({ settings: { ai_consent: "yes", ai_server: "model", ai_model: "test" } });
  vi.spyOn(backend, "aiPaused").mockResolvedValue([task]);
  const ask = vi.spyOn(backend, "aiAsk");
  await store.getState().restoreHanko();
  const toast = store.getState().toast;
  expect(toast?.text).toContain("resume");
  expect(toast?.text).not.toContain(task.question);
  toast?.action?.run();
  expect(store.getState().askOpen).toBe(true);
  expect(ask).not.toHaveBeenCalled();
});
