import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { AiAnswer, AiStep } from "../types";
import { createAppStore } from "./index";

const interruption = { message: "The connection closed.", resumable: true };
const answered = (id: number) => ({ text: "Done.", sources: [{ id }] }) as AiAnswer;
const step = (read: number): AiStep => ({ token: "", n: 2, tool: "collect", read, total: 160, done: read === 160, about: "" });
afterEach(() => vi.restoreAllMocks());

it("resumes the original question, scope and earlier sources in place with a new review token", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockResolvedValueOnce(answered(10)).mockImplementationOnce(async (_, _id, _earlier, _token, hear) => {
    hear.step({ ...step(0), n: 1, tool: "sql", done: true });
    hear.step(step(23));
    throw interruption;
  });
  store.setState({ messageId: 7 });
  await store.getState().askHanko("Which invoices arrived?");
  await store.getState().askHanko("How much?");
  const [first, failed] = store.getState().chat;
  const previous = ask.mock.lastCall![3];
  expect(failed.failed).toBe(interruption.message);
  store.setState({ messageId: 8 });
  ask.mockResolvedValueOnce(answered(99));
  await store.getState().reask(first.id);
  let finish!: (value: AiAnswer) => void;
  ask.mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
  const resuming = store.getState().resumeHanko(failed.id);
  await store.getState().resumeHanko(failed.id);
  expect(ask).toHaveBeenCalledTimes(4);
  const [question, scope, earlier, token, hear, resume] = ask.mock.lastCall!;
  expect([question, scope, earlier]).toEqual(["How much?", 7, [{ question: first.question, sources: [10] }]]);
  expect(token).not.toBe(previous);
  expect(resume).toBe(previous);
  expect(store.getState().chat[1]).toMatchObject({ busy: true, steps: failed.steps, failed: null });
  hear.step(step(68));
  expect(store.getState().chat[1].steps.map(s => [s.n, s.read])).toEqual([[1, 0], [2, 68]]);
  finish(answered(2));
  await resuming;
  expect(store.getState().chat).toHaveLength(2);
  expect(store.getState().chat[1]).toMatchObject({ id: failed.id, busy: false, failed: null, result: answered(2) });
  await store.getState().resumeHanko(failed.id);
  expect(ask).toHaveBeenCalledTimes(4);
});

it("uses the latest checkpoint across failures and never silently restarts an expired run", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue(interruption);
  await store.getState().askHanko("What is due?");
  const { id } = store.getState().chat[0];
  await store.getState().resumeHanko(id);
  const latest = ask.mock.lastCall![3];
  ask.mockRejectedValueOnce("Progress expired.");
  await store.getState().resumeHanko(id);
  expect(ask.mock.lastCall![5]).toBe(latest);
  expect(store.getState().chat[0].failed).toBe("Progress expired.");
  await store.getState().resumeHanko(id);
  expect(ask).toHaveBeenCalledTimes(3);
});

it("discards saved work on restart and when clearing the chat", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue(interruption);
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue();
  await store.getState().askHanko("What changed?");
  const first = ask.mock.lastCall![3];
  await store.getState().reask(store.getState().chat[0].id);
  expect(stop).toHaveBeenCalledWith(first);
  expect(ask.mock.lastCall![5]).toBeUndefined();
  store.getState().clearChat();
  expect(stop).toHaveBeenCalledWith(ask.mock.lastCall![3]);
  expect(store.getState().chat).toEqual([]);
});

it("stopping resume discards the consumed checkpoint and ignores late replies", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockImplementationOnce(async (_, _id, _earlier, _token, hear) => {
    hear.step(step(23));
    throw interruption;
  });
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue();
  await store.getState().askHanko("What changed?");
  const { id } = store.getState().chat[0];
  ask.mockResolvedValueOnce(answered(1));
  const resumed = store.getState().resumeHanko(id);
  store.getState().stopHanko();
  await resumed;
  expect(stop).toHaveBeenCalledWith(ask.mock.lastCall![3]);
  expect(store.getState().chat[0]).toMatchObject({ result: null, steps: [] });
  await store.getState().resumeHanko(id);
  expect(ask).toHaveBeenCalledTimes(2);
});

it("search reports the error and releases progress it cannot resume", async () => {
  const store = createAppStore();
  const ask = vi.spyOn(backend, "aiAsk").mockRejectedValue(interruption);
  const stop = vi.spyOn(backend, "aiStop").mockResolvedValue();
  await store.getState().ask("What changed?");
  expect(store.getState().answer?.failed).toBe(interruption.message);
  expect(stop).toHaveBeenCalledWith(ask.mock.lastCall![3]);
});

it("the sample backend rejects unavailable checkpoints without re-running the question", async () => {
  const hear = { step: vi.fn(), review: vi.fn() };
  const error = backend.aiAsk("What changed?", null, [], "fresh", hear, "missing").catch(e => e);
  await Promise.resolve();
  expect(hear.review).not.toHaveBeenCalled();
  expect(await error).toBeInstanceOf(Error);
  expect(hear.step).not.toHaveBeenCalled();
});
