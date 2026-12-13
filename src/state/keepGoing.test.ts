// Ask Hanko: a question whose answer ran out of requests goes on from what it had.
import { expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { AiAnswer } from "../types";
import { createAppStore } from "./index";

const source = (id: number) => ({ id });
const answer = (patch: object = {}) => ({ text: "Send it by Friday. [1]", requestId: 1, held: null, sources: [source(1)], tookMs: 5, incomplete: null, leftOut: 0, ...patch }) as unknown as AiAnswer;

it("a question that goes on takes the messages it had so far along, and keeps its answer until there is a new one", async () => {
  const ask = vi.spyOn(backend, "aiAsk");
  const store = createAppStore();
  ask.mockResolvedValueOnce(answer({ sources: [source(10)] }));
  await store.getState().askHanko("Who?");
  ask.mockResolvedValueOnce(answer({ sources: [source(11), source(12)], cut: true }));
  await store.getState().askHanko("When?");
  ask.mockRejectedValueOnce("The server said no.");
  const { id } = store.getState().chat[1];
  await store.getState().keepGoing(id);
  expect(ask.mock.lastCall?.slice(0, 3)).toEqual(["When?", null, [{ question: "Who?", sources: [10] }, { question: "When?", sources: [11, 12] }]]);
  expect(store.getState().chat[1]).toMatchObject({ busy: false, result: { cut: true }, failed: "The server said no." });
  ask.mockResolvedValueOnce(answer({ requestId: 2 }));
  await store.getState().keepGoing(id);
  expect(store.getState().chat).toHaveLength(2);
  expect(store.getState().chat[1]).toMatchObject({ result: { requestId: 2 }, failed: null });
});
