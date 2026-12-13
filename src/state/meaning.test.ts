// Search by meaning: nothing is downloaded, and no mail goes to a server, before the user agreed to exactly that.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import type { MeaningModel, MeaningStatus } from "../types";
import { createAppStore } from "./index";

const status = (patch: Partial<MeaningStatus> = {}): MeaningStatus => ({ state: "off", model: null, modelHere: false, downloadBytes: 0, downloaded: 0, indexed: 0, total: 0, diskBytes: 0, error: null, next: null, server: null, slowProcessor: false, vectorsHere: false, filesAgreed: false, ...patch });
const model = (id: MeaningModel["id"], patch: Partial<MeaningModel> = {}): MeaningModel => ({ id, bytes: 1, languages: "many", licence: "MIT", here: false, recommended: id === "standard", ...patch });
const SERVER = { kind: "server", address: "https://vectors.example/v1", model: "small", key: "secret-key" } as const;
const ESTIMATE = { messages: 1200, tokens: 400_000 };

let choose: MockInstance<typeof backend.meaningChoose>;
let on: MockInstance<typeof backend.meaningOn>;
let estimate: MockInstance<typeof backend.meaningServerEstimate>;
const open = (meaning: MeaningStatus | null = status(), meaningModels = [model("basic"), model("standard"), model("advanced")]) => {
  const store = createAppStore();
  store.setState({ meaning, meaningModels });
  return store;
};
beforeEach(() => {
  choose = vi.spyOn(backend, "meaningChoose").mockResolvedValue(status({ state: "downloading" }));
  on = vi.spyOn(backend, "meaningOn").mockResolvedValue(status({ state: "indexing" }));
  estimate = vi.spyOn(backend, "meaningServerEstimate").mockResolvedValue(ESTIMATE);
});
afterEach(() => void vi.restoreAllMocks());

describe("choosing a model", () => {
  it("only proposes it, until the user agrees", async () => {
    const store = open();
    await store.getState().askMeaning({ kind: "local", id: "basic" });
    expect(store.getState().meaningAsked).toEqual({ choice: { kind: "local", id: "basic" }, estimate: null });
    expect(choose).not.toHaveBeenCalled();
    await store.getState().agreeMeaning();
    expect(choose.mock.calls).toEqual([[{ kind: "local", id: "basic" }]]);
    expect(store.getState()).toMatchObject({ meaningAsked: null, meaning: { state: "downloading" } });
  });

  it("does nothing when the user declines, or agrees to nothing", async () => {
    const store = open();
    await store.getState().agreeMeaning();
    await store.getState().askMeaning(SERVER);
    store.getState().declineMeaning();
    expect(store.getState().meaningAsked).toBeNull();
    await store.getState().agreeMeaning();
    expect(choose).not.toHaveBeenCalled();
  });

  it("takes one agreement once", async () => {
    const store = open();
    await store.getState().askMeaning({ kind: "local", id: "basic" });
    await Promise.all([store.getState().agreeMeaning(), store.getState().agreeMeaning()]);
    expect(choose).toHaveBeenCalledTimes(1);
  });
});

describe("choosing a server", () => {
  it("says what would be sent, and agrees to the address that was shown", async () => {
    const store = open();
    const typed = { ...SERVER, address: " https://vectors.example/v1 " };
    await store.getState().askMeaning(typed);
    expect(store.getState().meaningAsked).toEqual({ choice: SERVER, estimate: ESTIMATE });
    typed.address = "https://other.example/v1"; // the form goes on changing
    await store.getState().agreeMeaning();
    expect(choose.mock.calls).toEqual([[{ ...SERVER, agreed: true }]]);
  });

  it("cannot be agreed to before the amount is known", async () => {
    estimate.mockReturnValue(new Promise(() => undefined));
    const store = open();
    void store.getState().askMeaning(SERVER);
    await store.getState().agreeMeaning();
    expect(choose).not.toHaveBeenCalled();
    expect(store.getState().meaningAsked).toMatchObject({ estimate: null });
  });

  it("is not proposed when the amount cannot be counted", async () => {
    estimate.mockRejectedValue("The mail is locked.");
    const store = open();
    await store.getState().askMeaning(SERVER);
    expect(store.getState()).toMatchObject({ meaningAsked: null, toast: { text: "The mail is locked." } });
  });

  it("asks again for another address; an agreement never carries over", async () => {
    const store = open();
    await store.getState().askMeaning(SERVER);
    await store.getState().agreeMeaning();
    const other = { ...SERVER, address: "https://other.example/v1" };
    await store.getState().askMeaning(other);
    expect(choose).toHaveBeenCalledTimes(1);
    await store.getState().agreeMeaning();
    expect(choose).toHaveBeenLastCalledWith({ ...other, agreed: true });
  });

  it("keeps the amount of a proposal that was replaced out of the new one", async () => {
    let answer!: (e: typeof ESTIMATE) => void;
    estimate.mockReturnValueOnce(new Promise((r) => (answer = r)));
    const store = open();
    const first = store.getState().askMeaning(SERVER);
    await store.getState().askMeaning({ kind: "local", id: "basic" });
    answer(ESTIMATE);
    await first;
    expect(store.getState().meaningAsked).toEqual({ choice: { kind: "local", id: "basic" }, estimate: null });
  });

  it("forgets the key when it is done, also after an error, and never shows it", async () => {
    choose.mockRejectedValue("The server refused the key.");
    const store = open();
    await store.getState().askMeaning(SERVER);
    await store.getState().agreeMeaning();
    expect(store.getState().toast?.text).toBe("The server refused the key.");
    expect(JSON.stringify(store.getState())).not.toContain("secret-key");
  });
});

describe("the switch", () => {
  it("asks first when the model is not on this computer", async () => {
    const store = open(status({ model: "basic" }));
    await store.getState().meaningOn();
    expect(store.getState().meaningAsked?.choice).toEqual({ kind: "local", id: "basic" });
    expect([on.mock.calls, choose.mock.calls]).toEqual([[], []]);
  });

  it("proposes the recommended model the first time", async () => {
    const store = open();
    await store.getState().meaningOn();
    expect(store.getState().meaningAsked?.choice).toEqual({ kind: "local", id: "standard" });
  });

  it("switches on when the model is here, or when a server is used", async () => {
    for (const was of [status({ model: "basic", modelHere: true }), status({ model: "server", server: "vectors.example" })]) {
      const store = open(was);
      await store.getState().meaningOn();
      expect(store.getState()).toMatchObject({ meaningAsked: null, meaning: { state: "indexing" } });
    }
    expect(on).toHaveBeenCalledTimes(2);
  });

  it("switches, resets, removes and cancels without ever choosing", async () => {
    const calls = { meaningOff: "meaningOff", meaningReset: "meaningReset", meaningRemove: "meaningRemove", meaningCancelDownload: "cancelMeaningDownload" } as const;
    for (const [method, action] of Object.entries(calls) as [keyof typeof calls, (typeof calls)[keyof typeof calls]][]) {
      const called = vi.spyOn(backend, method).mockResolvedValue(status({ diskBytes: 7 }));
      const store = open(status({ model: "basic", modelHere: true }));
      await store.getState()[action]();
      expect(called).toHaveBeenCalledTimes(1);
      expect(store.getState().meaning?.diskBytes).toBe(7);
    }
    expect(choose).not.toHaveBeenCalled();
  });

  it("keeps the status when a change fails, and says why", async () => {
    vi.spyOn(backend, "meaningReset").mockRejectedValue("The disk is full.");
    const store = open(status({ state: "ready" }));
    await store.getState().meaningReset();
    expect(store.getState()).toMatchObject({ meaning: { state: "ready" }, toast: { text: "The disk is full." } });
  });
});

describe("what is shown", () => {
  it("loads the status, the models and the saved server", async () => {
    const saved = { address: SERVER.address, model: "small", hasKey: true };
    vi.spyOn(backend, "meaningStatus").mockResolvedValue(status({ state: "ready" }));
    vi.spyOn(backend, "meaningModels").mockResolvedValue([model("basic")]);
    vi.spyOn(backend, "meaningServer").mockResolvedValue(saved);
    const store = open(null, []);
    await store.getState().loadMeaning();
    expect(store.getState()).toMatchObject({ meaning: { state: "ready" }, meaningModels: [{ id: "basic" }], meaningServer: saved });
  });

  it("tells how a test went, without saving or choosing", async () => {
    const test = vi.spyOn(backend, "meaningTestServer").mockResolvedValueOnce({ dimensions: 8 }).mockRejectedValueOnce("The server refused the key.");
    const store = open();
    await store.getState().testMeaningServer({ address: " https://vectors.example/v1", model: "small" }, "");
    expect(test).toHaveBeenCalledWith({ address: "https://vectors.example/v1", model: "small" }, null);
    expect(store.getState().meaningTested).toMatchObject({ ok: true });
    await store.getState().testMeaningServer({ address: "https://vectors.example/v1", model: "small" }, "k");
    expect(store.getState().meaningTested).toEqual({ ok: false, text: "The server refused the key." });
    expect(choose).not.toHaveBeenCalled();
  });

  it("follows the engine's progress", () => {
    let tell!: (s: MeaningStatus) => void;
    vi.spyOn(backend, "onMeaningProgress").mockImplementation((l) => ((tell = l), () => undefined));
    const store = open();
    store.getState().listen();
    tell(status({ state: "indexing", indexed: 5, total: 10 }));
    expect(store.getState().meaning).toMatchObject({ state: "indexing", indexed: 5 });
  });
});

it("cannot be changed as a plain setting", async () => {
  const write = vi.spyOn(backend, "setSetting");
  const store = open();
  await expect(store.getState().setSetting("meaning_model", "basic")).rejects.toThrow();
  expect(write).not.toHaveBeenCalled();
  expect(store.getState().settings).toEqual({});
});

describe("attached files and a server", () => {
  const inUse = status({ state: "ready", model: "server", server: "vectors.example" });
  it("records the agreement only once it was given for the server that was named", async () => {
    const agreed = vi.spyOn(backend, "meaningFilesAgreed").mockResolvedValue({ ...inUse, filesAgreed: true });
    const store = open(inUse);
    await store.getState().agreeMeaningFiles();
    store.getState().askMeaningFiles();
    expect(store.getState().meaningFilesAsked).toBe("vectors.example");
    store.getState().declineMeaningFiles();
    await store.getState().agreeMeaningFiles();
    store.getState().askMeaningFiles();
    store.setState({ meaning: { ...inUse, server: "other.example" } });
    await store.getState().agreeMeaningFiles();
    expect(agreed).not.toHaveBeenCalled();
    store.getState().askMeaningFiles();
    await Promise.all([store.getState().agreeMeaningFiles(), store.getState().agreeMeaningFiles()]);
    expect(agreed).toHaveBeenCalledTimes(1);
    expect(store.getState()).toMatchObject({ meaningFilesAsked: null, meaning: { filesAgreed: true } });
  });

  it("asks nothing when no server is used, or it was agreed to", () => {
    for (const was of [null, status({ state: "ready", model: "basic" }), { ...inUse, filesAgreed: true }]) {
      const store = open(was);
      store.getState().askMeaningFiles();
      expect(store.getState().meaningFilesAsked).toBeNull();
    }
  });
});

describe("building again with a server", () => {
  it("counts again what would be sent, and proposes nothing", async () => {
    const store = open(status({ state: "ready", model: "server", server: "vectors.example" }));
    store.setState({ meaningEstimate: { messages: 1, tokens: 2 } });
    const counting = store.getState().loadMeaningEstimate();
    expect(store.getState().meaningEstimate).toBeNull();
    await counting;
    expect(store.getState()).toMatchObject({ meaningEstimate: ESTIMATE, meaningAsked: null });
  });

  it("has no number when it cannot be counted", async () => {
    estimate.mockRejectedValue("The mail is locked.");
    const store = open();
    await store.getState().loadMeaningEstimate();
    expect(store.getState().meaningEstimate).toBeNull();
  });
});
