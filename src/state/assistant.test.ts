// Ask Hanko: what a question is about, what it may send, and what is left when it is stopped or replaced on the way.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import type { AiAnswer, AiReview, AiSource, AiStep } from "../types";
import { createAppStore } from "./index";

const source = (id: number, date = 1) => ({ id, date }) as AiSource;
const answer = (patch: Partial<AiAnswer> = {}) => ({ text: "Send it by Friday. [1]", requestId: 1, held: null, sources: [source(1)], tookMs: 5, incomplete: null, leftOut: 0, ...patch }) as AiAnswer;
const step = (n: number, patch: Partial<AiStep> = {}): AiStep => ({ token: "", n, tool: "sql", about: "", read: 0, total: 0, done: false, ...patch });
const asks = (number: number): AiReview => ({ token: "", number, host: "ai.example", instruction: "i", text: `request ${number}`, hidden: [] });
function later<T>() {
  let resolve!: (value: T) => void, reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

const open = () => createAppStore();
type Store = ReturnType<typeof open>;
const turn = (store: Store) => store.getState().chat[0];
let ask: MockInstance<typeof backend.aiAsk>;
let stop: MockInstance<typeof backend.aiStop>;
let allow: MockInstance<typeof backend.aiAllow>;
/** The listeners the last question was asked with. */
const heard = () => ask.mock.lastCall![4];
const reviewed = (store: Store, text: string) => vi.waitFor(() => expect(store.getState().sendPreview?.text).toBe(text));

beforeEach(() => {
  ask = vi.spyOn(backend, "aiAsk").mockImplementation(async () => answer());
  stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  allow = vi.spyOn(backend, "aiAllow").mockResolvedValue(undefined);
});
afterEach(() => void vi.restoreAllMocks());

describe("what a question is about", () => {
  it("asks about all allowed mail on a sender group, even when its first message was open", async () => {
    const store = open();
    store.setState({ messageId: 3 });
    store.setState({ senderGroup: "news@example.org" });
    await store.getState().askHanko("What is due?");
    expect(ask.mock.lastCall?.[1]).toBeNull();
    store.setState({ senderGroup: null });
    expect(store.getState().askScope).toBe("conversation");
  });

  it("is the open conversation while a message is open", async () => {
    const store = open();
    expect(store.getState().askScope).toBe("all");
    store.setState({ messageId: 3 });
    expect(store.getState().askScope).toBe("conversation");
    await store.getState().askHanko("What are the dates?");
    expect(ask.mock.lastCall?.slice(0, 3)).toEqual(["What are the dates?", 3, []]);
    store.setState({ messageId: 4 });
    expect(turn(store)).toMatchObject({ messageId: 3, busy: false, result: { requestId: 1 } });
  });

  it("stays all mail once chosen, until the chat is cleared", async () => {
    const store = open();
    store.setState({ messageId: 3 });
    store.getState().setAskScope("all");
    store.setState({ messageId: 4 });
    expect(store.getState().askScope).toBe("all");
    await store.getState().askHanko("When?");
    expect(ask.mock.lastCall?.[1]).toBeNull();
    store.getState().clearChat();
    expect(store.getState().askScope).toBe("conversation");
  });

  it("takes the last four questions along with the messages they were answered from, not the answers", async () => {
    const store = open();
    for (const [i, q] of ["1", "2", "3", "4", "5"].entries()) {
      ask.mockResolvedValueOnce(answer({ sources: [source(10 + i)] }));
      await store.getState().askHanko(q);
    }
    await store.getState().askHanko("6");
    const earlier = [["2", 11], ["3", 12], ["4", 13], ["5", 14]].map(([question, id]) => ({ question, sources: [id] }));
    expect(ask.mock.lastCall?.[2]).toEqual(earlier);
    // Asked again, a question takes only those before it.
    await store.getState().reask(store.getState().chat[1].id);
    expect(ask.mock.lastCall?.slice(0, 3)).toEqual(["2", null, [{ question: "1", sources: [10] }]]);
  });
});

describe("while a question runs", () => {
  it("each step is told once, with how far it is", async () => {
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().askHanko("When?");
    heard().step(step(1));
    heard().step(step(2, { tool: "collect", read: 5, total: 20 }));
    heard().step(step(1, { done: true }));
    heard().step(step(2, { tool: "collect", read: 10, total: 20 }));
    expect(turn(store).steps.map((s) => [s.n, s.read, s.done])).toEqual([[1, 0, true], [2, 10, false]]);
    reply.resolve(answer());
    await asking;
    expect(turn(store)).toMatchObject({ busy: false, failed: null, result: { requestId: 1 } });
  });

  it("each request waits until it is allowed, or all the rest are", async () => {
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    const store = open();
    void store.getState().askHanko("When?");
    const token = ask.mock.lastCall![3];
    heard().review(asks(1));
    await reviewed(store, "request 1");
    expect(allow).not.toHaveBeenCalled();
    store.getState().sendPreview!.answer("request 1");
    await vi.waitFor(() => expect(allow).toHaveBeenLastCalledWith(token, 1));
    expect(store.getState().sendPreview).toBeNull();
    heard().review(asks(2));
    await reviewed(store, "request 2");
    store.getState().sendPreview!.allowRest!();
    await vi.waitFor(() => expect(allow).toHaveBeenLastCalledWith(token, undefined));
    expect(store.getState().sendPreview).toBeNull();
  });

  it("a review waits for the one that is open", async () => {
    vi.spyOn(backend, "aiPreview").mockResolvedValue({ host: "h", instruction: "", text: "a summary", hidden: [], held: null });
    vi.spyOn(backend, "aiRun").mockResolvedValue(answer());
    ask.mockReturnValueOnce(later<AiAnswer>().promise);
    const store = open();
    store.setState({ settings: {} });
    const summary = store.getState().summarize(1, false);
    await reviewed(store, "a summary");
    void store.getState().askHanko("When?");
    heard().review(asks(1));
    await new Promise((r) => setTimeout(r));
    expect(store.getState().sendPreview?.text).toBe("a summary");
    store.getState().sendPreview!.answer("a summary");
    await summary;
    await reviewed(store, "request 1");
  });
});

describe("stopping", () => {
  it("ends the request, removes the question and drops what still comes", async () => {
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().askHanko("When?");
    store.getState().stopHanko();
    expect(stop).toHaveBeenCalledWith(expect.stringMatching(/^ask-/));
    expect(store.getState().chat).toEqual([]);
    heard().step(step(1));
    heard().review(asks(1));
    reply.resolve(answer());
    await asking;
    expect(store.getState().chat).toEqual([]);
    expect(store.getState().sendPreview).toBeNull();
  });

  it("closes the review, and nothing is allowed", async () => {
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().askHanko("When?");
    heard().review(asks(1));
    await reviewed(store, "request 1");
    store.getState().stopHanko();
    reply.reject("Stopped.");
    await asking;
    expect(store.getState().sendPreview).toBeNull();
    expect(allow).not.toHaveBeenCalled();
  });

  it("a cancelled review ends its own question only", async () => {
    const store = open();
    await store.getState().askHanko("First?");
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    stop.mockImplementation(async () => reply.reject("Stopped."));
    const asking = store.getState().askHanko("Second?");
    heard().review(asks(1));
    await reviewed(store, "request 1");
    store.getState().sendPreview!.answer(null);
    await asking;
    expect(allow).not.toHaveBeenCalled();
    expect(store.getState().chat.map((t) => t.question)).toEqual(["First?"]);
  });

  it("a second question takes the place of one still running, and clearing ends it", async () => {
    const first = later<AiAnswer>();
    ask.mockReturnValueOnce(first.promise);
    const store = open();
    const asking = store.getState().askHanko("First?");
    await store.getState().askHanko("Second?");
    first.resolve(answer({ text: "late" }));
    await asking;
    expect(store.getState().chat.map((t) => [t.question, t.busy])).toEqual([["Second?", false]]);
    ask.mockReturnValueOnce(later<AiAnswer>().promise);
    void store.getState().askHanko("Third?");
    store.getState().clearChat();
    expect(store.getState().chat).toEqual([]);
    expect(stop).toHaveBeenCalledTimes(2);
  });
});

describe("a question asked again", () => {
  it("keeps its answer when it fails, and takes the new one when it does not", async () => {
    const store = open();
    ask.mockRejectedValueOnce("The server said no.");
    await store.getState().askHanko("When?");
    expect(turn(store)).toMatchObject({ busy: false, result: null, failed: "The server said no." });
    const again = () => store.getState().reask(turn(store).id);
    await again();
    expect(turn(store)).toMatchObject({ busy: false, result: { requestId: 1 }, failed: null });
    ask.mockRejectedValueOnce("The server said no.");
    await again();
    expect(turn(store)).toMatchObject({ result: { requestId: 1 }, failed: "The server said no." });
    ask.mockResolvedValueOnce(answer({ requestId: 2 }));
    await again();
    expect(turn(store)).toMatchObject({ result: { requestId: 2 }, failed: null });
  });

  it("and stopped goes back to its answer", async () => {
    const store = open();
    await store.getState().askHanko("When?");
    const before = turn(store);
    ask.mockReturnValueOnce(later<AiAnswer>().promise);
    void store.getState().reask(before.id);
    expect(turn(store)).toMatchObject({ busy: true, steps: [] });
    store.getState().stopHanko();
    expect(turn(store)).toEqual(before);
  });
});

describe("the search box", () => {
  it("lists the messages the answer is drawn from, newest first", async () => {
    ask.mockResolvedValueOnce(answer({ sources: [source(7, 10), source(8, 20)] }));
    const store = open();
    await store.getState().ask("When?");
    expect(ask.mock.lastCall?.slice(0, 3)).toEqual(["When?", null, []]);
    expect(store.getState().answer).toMatchObject({ busy: false, result: { requestId: 1 } });
    expect(store.getState().items.map((m) => m.id)).toEqual([8, 7]);
  });

  it.each([["closing the answer", (s: Store) => s.getState().closeAnswer()], ["other words", (s: Store) => s.getState().setQuery("other")]])("%s ends the request", async (_name, leave) => {
    const reply = later<AiAnswer>();
    ask.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().ask("When?");
    leave(store);
    expect(stop).toHaveBeenCalledTimes(1);
    reply.resolve(answer());
    await asking;
    expect(store.getState().answer).toBeNull();
  });
});
