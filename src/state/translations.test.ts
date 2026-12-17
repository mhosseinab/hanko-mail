// Translating one message: what is asked for, what Stop leaves, and the original kept at hand.
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AiAnswer, AiRequestInput } from "../types";
import { createAppStore } from "./index";

const answer = (text: string) => ({ text, requestId: 1, held: null, sources: [], tookMs: 5, incomplete: null, leftOut: 0 }) as unknown as AiAnswer;
function later<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => (resolve = res));
  return { promise, resolve };
}

afterEach(() => void vi.restoreAllMocks());

describe("translate", () => {
  it("asks for the one message in the language chosen, and keeps the answer", async () => {
    const store = createAppStore();
    const runAi = vi.fn(async (_: AiRequestInput) => answer("Hallo"));
    store.setState({ runAi, aiAllowed: [4] });
    await store.getState().translate(4, true, "German");
    expect(runAi).toHaveBeenCalledWith({ kind: "translate", messageId: 4, to: "German", warned: true, allowed: true });
    expect(store.getState().translations[4]).toMatchObject({ busy: false, to: "German", failed: null, original: false });
    expect(store.getState().translations[4].result?.text).toBe("Hallo");
  });

  it("leaves nothing when it is stopped, even if the answer still comes", async () => {
    const store = createAppStore();
    const reply = later<AiAnswer>();
    store.setState({ runAi: () => reply.promise });
    const asked = store.getState().translate(4, false, "French");
    expect(store.getState().translations[4]?.busy).toBe(true);
    store.getState().stopTranslation(4);
    reply.resolve(answer("Bonjour"));
    await asked;
    expect(store.getState().translations[4]).toBeUndefined();
  });

  it("says why it failed", async () => {
    const store = createAppStore();
    store.setState({ runAi: async () => Promise.reject(new Error("The model server did not answer.")) });
    await store.getState().translate(4, false, "French");
    expect(store.getState().translations[4]).toMatchObject({ busy: false, result: null, failed: "The model server did not answer." });
  });

  it("shows the original and the translation in turn", async () => {
    const store = createAppStore();
    store.setState({ runAi: async () => answer("Hola") });
    await store.getState().translate(4, false, "Spanish");
    store.getState().showOriginal(4, true);
    expect(store.getState().translations[4].original).toBe(true);
    store.getState().showOriginal(4, false);
    expect(store.getState().translations[4].original).toBe(false);
  });
});
