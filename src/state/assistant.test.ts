// Ask Hanko: what a question may send, and what is left when it is stopped, replaced or edited on the way.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import { EMPTY_PLAN } from "../lib/query";
import type { AiAnswer, AiFound, AiPreview, AiSource, MessageSummary, SearchPlan } from "../types";
import { createAppStore } from "./index";

const answer = (patch: Partial<AiAnswer> = {}): AiAnswer => ({ text: "Send it by Friday. [1]", subject: null, requestId: 1, held: null, sources: [{ id: 1, date: 1 } as AiSource], remembered: [], forgotten: [], tookMs: 5, checks: [], rows: [], totals: [], read: 1, matching: 1, requests: 1, incomplete: null, ...patch });
const foundBy = (plan: SearchPlan): AiFound => ({ plan, total: 1, messages: [{ id: 7, date: 1 } as MessageSummary], heldBack: 0, withoutText: 0, filesUnread: 0, loosened: [], byMeaning: 0, meaningFailed: null });
function later<T>() {
  let resolve!: (value: T) => void, reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}
const soon = () => new Promise((r) => setTimeout(r));

const open = (settings: Record<string, string> = { ai_preview: "off" }) => {
  const store = createAppStore();
  store.setState({ settings });
  return store;
};
let plan: MockInstance<typeof backend.aiPlan>;
let search: MockInstance<typeof backend.aiSearch>;
let run: MockInstance<typeof backend.aiRun>;
let stop: MockInstance<typeof backend.aiStop>;
beforeEach(() => {
  plan = vi.spyOn(backend, "aiPlan").mockImplementation(async () => ({ ...EMPTY_PLAN, words: ["friday"] }));
  search = vi.spyOn(backend, "aiSearch").mockImplementation(async (_q, p) => foundBy(p));
  run = vi.spyOn(backend, "aiRun").mockImplementation(async () => answer());
  stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
});
afterEach(() => void vi.restoreAllMocks());

describe("what a question is about", () => {
  it("is the open conversation while a message is open, and nothing is planned for it", async () => {
    const store = open();
    expect(store.getState().askScope).toBe("all");
    store.setState({ messageId: 3 });
    expect(store.getState().askScope).toBe("conversation");
    await store.getState().askHanko("What are the dates?");
    expect(plan).not.toHaveBeenCalled();
    expect(search).toHaveBeenCalledWith("What are the dates?", { ...EMPTY_PLAN, messageId: 3 });
    store.setState({ messageId: 4 });
    expect(store.getState().chat[0]).toMatchObject({ messageId: 3, busy: false, result: { requestId: 1 } });
  });

  it("stays all mail once chosen, until the chat is cleared", () => {
    const store = open();
    store.setState({ messageId: 3 });
    store.getState().setAskScope("all");
    store.setState({ messageId: 4 });
    expect(store.getState().askScope).toBe("all");
    store.getState().clearChat();
    expect(store.getState().askScope).toBe("conversation");
  });

  it("never takes the conversation or the earlier questions from the model, and passes no answers on", async () => {
    plan.mockImplementation(async () => ({ ...EMPTY_PLAN, messageId: 99, earlier: ["made up"] }));
    const store = open();
    for (const q of ["1", "2", "3", "4", "5"]) await store.getState().askHanko(q);
    await store.getState().askHanko("6");
    expect(plan.mock.lastCall?.slice(0, 2)).toEqual(["6", ["2", "3", "4", "5"]]);
    expect(search.mock.lastCall?.[1]).toMatchObject({ messageId: null, earlier: ["2", "3", "4", "5"] });
  });

  it.each(["list", "count", "latest"] as const)("a %s is answered by the search alone", async (operation) => {
    plan.mockImplementation(async () => ({ ...EMPTY_PLAN, operation }));
    const store = open();
    await store.getState().askHanko("How many?");
    expect(run).not.toHaveBeenCalled();
    expect(store.getState().chat[0]).toMatchObject({ busy: false, step: null, found: { total: 1 }, result: null });
  });
});

describe("stopping", () => {
  it.each([["planning", () => plan], ["searching", () => search], ["answering", () => run]] as const)("while %s ends the request, removes the question and drops a late reply", async (step, method) => {
    const reply = later<never>();
    (method() as unknown as { mockReturnValueOnce: (p: Promise<never>) => void }).mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().askHanko("When?");
    await vi.waitFor(() => expect(store.getState().chat[0]?.step).toBe(step));
    await soon();
    store.getState().stopHanko();
    expect(stop).toHaveBeenCalledWith(expect.stringMatching(/^ask-/));
    expect(store.getState().chat).toEqual([]);
    const calls = run.mock.calls.length;
    reply.resolve({ ...EMPTY_PLAN, ...answer() } as never);
    await asking;
    expect(store.getState().chat).toEqual([]);
    expect(run.mock.calls.length).toBe(calls); // nothing goes out after a stop
  });

  it("closes the review, and nothing is sent", async () => {
    vi.spyOn(backend, "aiPreview").mockResolvedValue({ host: "h", instruction: "", text: "t", hidden: [], held: null } as AiPreview);
    const store = open({});
    const asking = store.getState().askHanko("When?");
    await vi.waitFor(() => expect(store.getState().sendPreview).not.toBeNull());
    store.getState().stopHanko();
    await asking;
    expect(store.getState().sendPreview).toBeNull();
    expect(store.getState().chat).toEqual([]);
    expect(run).not.toHaveBeenCalled();
  });

  it("a cancelled review removes its own question only", async () => {
    vi.spyOn(backend, "aiPreview").mockResolvedValue({ host: "h", instruction: "", text: "t", hidden: [], held: null } as AiPreview);
    const store = open();
    await store.getState().askHanko("First?");
    store.setState({ settings: {} });
    const asking = store.getState().askHanko("Second?");
    await vi.waitFor(() => expect(store.getState().sendPreview).not.toBeNull());
    store.getState().sendPreview!.answer(null);
    await asking;
    expect(store.getState().chat.map((t) => t.question)).toEqual(["First?"]);
  });

  it("a second question takes the place of one still running, and clearing ends it", async () => {
    const first = later<AiAnswer>();
    run.mockReturnValueOnce(first.promise);
    const store = open();
    const asking = store.getState().askHanko("First?");
    await vi.waitFor(() => expect(run).toHaveBeenCalledTimes(1));
    await store.getState().askHanko("Second?");
    first.resolve(answer({ text: "late" }));
    await asking;
    expect(store.getState().chat.map((t) => [t.question, t.busy])).toEqual([["Second?", false]]);
    run.mockReturnValueOnce(later<AiAnswer>().promise);
    void store.getState().askHanko("Third?");
    store.getState().clearChat();
    expect(store.getState().chat).toEqual([]);
  });

  it("a failure stays with its question", async () => {
    run.mockRejectedValueOnce("The server said no.");
    const store = open();
    await store.getState().askHanko("When?");
    expect(store.getState().chat[0]).toMatchObject({ busy: false, step: null, failed: "The server said no." });
  });
});

describe("changing the filters", () => {
  const asked = async () => {
    const store = open();
    await store.getState().askHanko("When?");
    run.mockClear();
    return { store, id: store.getState().chat[0].id, turn: () => store.getState().chat[0] };
  };

  it("searches here only, and marks the answer as older until it is asked again", async () => {
    const { store, id, turn } = await asked();
    await store.getState().editPlan(id, { from: "Theo", messageId: 5 });
    expect(run).not.toHaveBeenCalled();
    expect(turn()).toMatchObject({ outdated: true, plan: { from: "Theo", messageId: null }, result: { requestId: 1 } });
    run.mockResolvedValueOnce(answer({ requestId: 2 }));
    await store.getState().reask(id);
    expect(run.mock.lastCall?.[0]).toMatchObject({ plan: { from: "Theo" } });
    expect(turn()).toMatchObject({ outdated: false, busy: false, result: { requestId: 2 } });
  });

  it("keeps the result of the last of two quick changes", async () => {
    const { store, id, turn } = await asked();
    const slow = later<AiFound>();
    search.mockReturnValueOnce(slow.promise);
    const first = store.getState().editPlan(id, { from: "A" });
    await store.getState().editPlan(id, { from: "B" });
    slow.resolve(foundBy({ ...EMPTY_PLAN, from: "A" }));
    await first;
    expect(turn().found?.plan.from).toBe("B");
  });

  it("while the question is being answered ends that request", async () => {
    const reply = later<AiAnswer>();
    run.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().askHanko("When?");
    await vi.waitFor(() => expect(run).toHaveBeenCalled());
    await store.getState().editPlan(store.getState().chat[0].id, { unread: true });
    reply.resolve(answer());
    await asking;
    expect(stop).toHaveBeenCalledTimes(1);
    expect(store.getState().chat[0]).toMatchObject({ busy: false, step: null, result: null, outdated: true, plan: { unread: true } });
  });

  it("a question asked again and stopped goes back to its answer", async () => {
    const { store, id, turn } = await asked();
    await store.getState().editPlan(id, { unread: true });
    const before = turn();
    run.mockReturnValueOnce(later<AiAnswer>().promise);
    void store.getState().reask(id);
    await vi.waitFor(() => expect(run).toHaveBeenCalled());
    store.getState().stopHanko();
    expect(turn()).toEqual(before);
  });
});

describe("the search box", () => {
  it("lists what a search alone found", async () => {
    plan.mockImplementation(async () => ({ ...EMPTY_PLAN, operation: "list" }));
    const store = open();
    await store.getState().ask("Which are unread?");
    expect(run).not.toHaveBeenCalled();
    expect(store.getState().answer).toMatchObject({ busy: false, result: null, found: { total: 1 } });
    expect(store.getState().items.map((m) => m.id)).toEqual([7]);
  });

  it.each([["closing the answer", (s: ReturnType<typeof open>) => s.getState().closeAnswer()], ["other words", (s: ReturnType<typeof open>) => s.getState().setQuery("other")]])("%s ends the request", async (_name, leave) => {
    const reply = later<AiAnswer>();
    run.mockReturnValueOnce(reply.promise);
    const store = open();
    const asking = store.getState().ask("When?");
    await vi.waitFor(() => expect(run).toHaveBeenCalled());
    leave(store);
    expect(stop).toHaveBeenCalledTimes(1);
    reply.resolve(answer());
    await asking;
    expect(store.getState().answer).toBeNull();
  });
});
