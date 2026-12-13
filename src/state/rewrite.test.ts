// A reply that looks facts up: the user sees each request, and whatever ends the reply ends it in the engine too,
// which would otherwise wait for an answer that never comes.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import type { AiAnswer, AiReview } from "../types";
import { createAppStore } from "./index";

const written = { text: "Yes, 3000 francs.", held: null, tookMs: 5 } as AiAnswer;
const asks = (number: number): AiReview => ({ token: "", number, host: "ai.example", instruction: "i", text: `request ${number}`, hidden: [] });
type Store = ReturnType<typeof createAppStore>;
let run: MockInstance<typeof backend.aiRun>;
let stop: MockInstance<typeof backend.aiStop>;
let allow: MockInstance<typeof backend.aiAllow>;
let end: (answer: AiAnswer) => void;
const token = () => run.mock.lastCall![2];
const reviewed = (store: Store, text: string) => vi.waitFor(() => expect(store.getState().sendPreview?.text).toBe(text));

/** A reply to message 1 on its way, its first request let go. */
async function replying(): Promise<Store> {
  const store = createAppStore();
  store.setState({ settings: { ai_preview: "on", ai_look_up: "on" } });
  store.setState({ accounts: await backend.listAccounts() });
  store.getState().compose({ accountId: 1, isReply: true, replyTo: { id: 1 } as never });
  store.setState({ aiNote: "Yes, at the price we agreed." });
  void store.getState().startRewrite("Polish", "Polish");
  await vi.waitFor(() => expect(store.getState().sendPreview).not.toBeNull());
  store.getState().sendPreview!.answer(store.getState().sendPreview!.text);
  await vi.waitFor(() => expect(run).toHaveBeenCalled());
  return store;
}

beforeEach(() => {
  // The draft is empty; there is no DOM here to read that from.
  vi.stubGlobal("DOMParser", class { parseFromString = () => ({ body: { querySelectorAll: () => [], textContent: "" } }); });
  run = vi.spyOn(backend, "aiRun").mockImplementation(() => new Promise((done) => (end = done)));
  stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  allow = vi.spyOn(backend, "aiAllow").mockResolvedValue(undefined);
});
afterEach(() => (vi.restoreAllMocks(), vi.unstubAllGlobals()));

describe("a reply that looks facts up", () => {
  it("shows each further request, as of a reply, and goes on when it is let go", async () => {
    const store = await replying();
    run.mock.lastCall![3]!.review(asks(2));
    await reviewed(store, "request 2");
    expect(store.getState().sendPreview).toMatchObject({ kind: "reply", scope: "Your reply" });
    store.getState().sendPreview!.answer("request 2");
    await vi.waitFor(() => expect(allow).toHaveBeenLastCalledWith(token(), 2));
    run.mock.lastCall![3]!.review(asks(3));
    await reviewed(store, "request 3");
    store.getState().sendPreview!.allowRest!();
    await vi.waitFor(() => expect(allow).toHaveBeenLastCalledWith(token(), undefined));
    end(written);
    await vi.waitFor(() => expect(store.getState().rewrite).toMatchObject({ state: "suggested", text: "Yes, 3000 francs." }));
    expect(stop).not.toHaveBeenCalled();
  });

  it("ends without a failure when a request is declined", async () => {
    run.mockImplementation((_r, _e, t) => new Promise((_, stopped) => void stop.mockImplementation(async (x) => void (x === t && stopped("Stopped.")))));
    const store = await replying();
    run.mock.lastCall![3]!.review(asks(2));
    await reviewed(store, "request 2");
    store.getState().sendPreview!.answer(null);
    await vi.waitFor(() => expect(store.getState().rewrite).toEqual({ state: "none" }));
    expect(stop).toHaveBeenCalledWith(token());
  });

  const exits: [string, (s: Store) => unknown][] = [
    ["Stop", (s) => s.getState().stopRewrite()],
    ["closing the composer", (s) => s.getState().closeCompose()],
    ["another draft", (s) => s.getState().compose()],
    ["trying again", (s) => s.getState().startRewrite("Shorter", "Shorter")],
  ];
  it.each(exits)("is ended in the engine, with its review, by %s", async (_name, exit) => {
    const store = await replying();
    const first = token();
    run.mock.lastCall![3]!.review(asks(2));
    await reviewed(store, "request 2");
    void exit(store);
    expect(stop).toHaveBeenCalledWith(first);
    await vi.waitFor(() => expect(store.getState().sendPreview?.text).not.toBe("request 2"));
    expect(allow).not.toHaveBeenCalled();
  });
});
