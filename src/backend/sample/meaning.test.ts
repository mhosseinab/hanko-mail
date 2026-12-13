// Search by meaning in the sample backend: every state the engine can be in, and what a search makes of it.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MeaningStatus } from "../../types";
import { sampleBackend as b } from "./index";
import { SCENES, showMeaning, type MeaningScene } from "./meaning";
import { settings } from "./state";

const now = () => b.meaningStatus();
const run = () => vi.advanceTimersByTimeAsync(20_000);
/** The states passed on the way, each once. */
function followed() {
  const states: string[] = [];
  const off = b.onMeaningProgress((s: MeaningStatus) => void (states[states.length - 1] !== s.state && states.push(s.state)));
  return { states, off };
}
const SERVER = { kind: "server", address: "https://vectors.example/v1", model: "small", key: "secret-key", agreed: true } as const;

beforeEach(() => void vi.useFakeTimers());
afterEach(() => {
  showMeaning("off");
  settings.set("ai_consent", "yes");
  settings.set("ai_ask", "on");
  settings.delete("ai_files");
  vi.useRealTimers();
});

describe("the states", () => {
  it.each<[MeaningScene, Partial<MeaningStatus>]>([
    ["off", { state: "off", model: null, modelHere: false, vectorsHere: false, diskBytes: 0 }],
    ["chosen", { state: "off", model: "standard", modelHere: true, vectorsHere: true }],
    ["downloading", { state: "downloading", model: "standard", modelHere: false, downloadBytes: 135_429_554 }],
    ["indexing", { state: "indexing", model: "standard", modelHere: true }],
    ["paused", { state: "paused", model: "server", server: "vectors.example" }],
    ["ready", { state: "ready", model: "standard", vectorsHere: true, error: null }],
    ["failed", { state: "failed", model: "standard", modelHere: false }],
    ["refused", { state: "failed", model: "server" }],
    ["changing", { state: "indexing", model: "basic", next: "advanced", vectorsHere: true }],
    ["server", { state: "ready", model: "server", modelHere: false, server: "vectors.example" }],
    ["slow", { state: "indexing", model: "advanced", slowProcessor: true }],
  ])("shows %s, and stays there", async (scene, expected) => {
    showMeaning(scene);
    expect(await now()).toMatchObject(expected);
    await run();
    expect(await now()).toMatchObject(expected);
  });

  it("has a test above for each, and an error where one is due", async () => {
    expect(Object.keys(SCENES)).toHaveLength(11);
    for (const scene of ["paused", "failed", "refused"] as const) {
      showMeaning(scene);
      expect((await now()).error).toBeTruthy();
    }
  });

  it("is off at the start, with three models of which one is recommended", async () => {
    expect((await b.meaningModels()).map((m) => [m.id, m.here, m.recommended])).toEqual([["basic", false, false], ["standard", false, true], ["advanced", false, false]]);
    expect(await b.meaningServer()).toBeNull();
  });
});

describe("a model on this computer", () => {
  it("is downloaded, then the mail is indexed, then it is ready", async () => {
    const { states, off } = followed();
    expect(await b.meaningChoose({ kind: "local", id: "standard" })).toMatchObject({ state: "downloading", downloaded: 0 });
    await run();
    off();
    expect(states).toEqual(["downloading", "indexing", "ready"]);
    const ready = await now();
    expect(ready).toMatchObject({ model: "standard", modelHere: true, vectorsHere: true });
    expect(ready.indexed).toBe(ready.total);
    expect(ready.diskBytes).toBeGreaterThan(135_429_554);
  });

  it("keeps its files when switched off, and needs no download to come back", async () => {
    showMeaning("ready");
    expect(await b.meaningOff()).toMatchObject({ state: "off", model: "standard", modelHere: true, vectorsHere: true });
    expect(await b.meaningOn()).toMatchObject({ state: "ready" });
  });

  it("never downloads by the switch alone", async () => {
    await expect(b.meaningOn()).rejects.toBeTruthy();
    showMeaning("failed");
    await expect(b.meaningOn()).rejects.toBeTruthy();
  });

  it("goes back to how it was when the download is cancelled", async () => {
    await b.meaningChoose({ kind: "local", id: "basic" });
    expect(await b.meaningCancelDownload()).toMatchObject({ state: "off", model: null });
    showMeaning("ready");
    await b.meaningChoose({ kind: "local", id: "basic" });
    expect(await b.meaningCancelDownload()).toMatchObject({ state: "ready", model: "standard", next: null });
    await run();
    expect(await now()).toMatchObject({ state: "ready", model: "standard" });
  });

  it("stays in use while another one is built, and is then deleted", async () => {
    showMeaning("ready");
    expect(await b.meaningChoose({ kind: "local", id: "basic" })).toMatchObject({ model: "standard", next: "basic", vectorsHere: true });
    await run();
    expect(await now()).toMatchObject({ state: "ready", model: "basic", next: null });
    expect((await b.meaningModels()).filter((m) => m.here).map((m) => m.id)).toEqual(["basic"]);
  });

  it("stays when the change is given up while the new index is made", async () => {
    showMeaning("changing");
    expect(await b.meaningCancelDownload()).toMatchObject({ state: "ready", model: "basic", next: null });
    expect((await b.meaningModels()).filter((m) => m.here).map((m) => m.id)).toEqual(["basic"]);
  });

  it("builds the index again without a download", async () => {
    showMeaning("ready");
    const { states, off } = followed();
    expect(await b.meaningReset()).toMatchObject({ state: "indexing", indexed: 0 });
    await run();
    off();
    expect(states).toEqual(["indexing", "ready"]);
  });

  it("is removed only while off, and then leaves nothing", async () => {
    showMeaning("ready");
    await expect(b.meaningRemove()).rejects.toBeTruthy();
    await b.meaningOff();
    expect(await b.meaningRemove()).toMatchObject({ state: "off", model: null, modelHere: false, vectorsHere: false, diskBytes: 0 });
  });
});

describe("a server", () => {
  it("is used only once its address was agreed to", async () => {
    await expect(b.meaningChoose({ ...SERVER, agreed: false })).rejects.toBeTruthy();
    expect(await now()).toMatchObject({ state: "off", model: null });
    await b.meaningChoose(SERVER);
    await run();
    expect(await now()).toMatchObject({ state: "ready", model: "server", server: "vectors.example" });
  });

  it("never gives the key back", async () => {
    await b.meaningChoose(SERVER);
    expect(await b.meaningServer()).toEqual({ address: SERVER.address, model: "small", hasKey: true });
    expect(JSON.stringify([await now(), await b.meaningModels()])).not.toContain("secret-key");
  });

  it("uses the saved key only for the address it was saved with", async () => {
    await b.meaningChoose(SERVER);
    await expect(b.meaningTestServer(SERVER, null)).resolves.toEqual({ dimensions: 1536 });
    await expect(b.meaningTestServer({ address: "https://other.example/v1", model: "small" }, null)).rejects.toBeTruthy();
    await b.meaningChoose({ ...SERVER, address: "https://other.example/v1", key: null });
    expect(await b.meaningServer()).toMatchObject({ hasKey: false });
  });

  it("must be reached safely, or be on this computer", async () => {
    await expect(b.meaningTestServer({ address: "http://vectors.example/v1", model: "small" }, "k")).rejects.toBeTruthy();
    await expect(b.meaningTestServer({ address: "http://localhost:11434/v1", model: "small" }, null)).resolves.toBeTruthy();
  });

  it("says what it would be sent, with the text of files when the AI may read them", async () => {
    const { messages, tokens } = await b.meaningServerEstimate();
    expect(messages).toBeGreaterThan(0);
    expect(tokens).toBeGreaterThan(messages);
    settings.set("ai_files", "on");
    expect((await b.meaningServerEstimate()).tokens).toBeGreaterThan(tokens);
  });

  it("is sent attached files only once that was agreed to for its address", async () => {
    await expect(b.meaningFilesAgreed()).rejects.toBeTruthy();
    await b.meaningChoose(SERVER);
    await run();
    expect(await now()).toMatchObject({ filesAgreed: false });
    expect(await b.meaningFilesAgreed()).toMatchObject({ filesAgreed: true });
    await b.meaningChoose({ ...SERVER, address: "https://other.example/v1" });
    await run();
    expect(await now()).toMatchObject({ server: "other.example", filesAgreed: false });
    settings.set("ai_files", "on"); // the question about the server then says so
    await b.meaningChoose(SERVER);
    await run();
    expect(await now()).toMatchObject({ server: "vectors.example", filesAgreed: true });
  });
});

it.each([["ai_consent", "no"], ["ai_ask", "off"]])("needs the AI features and questions: %s", async (key, value) => {
  settings.set(key, value);
  await expect(b.meaningChoose({ kind: "local", id: "basic" })).rejects.toBeTruthy();
  expect(await now()).toMatchObject({ state: "off" });
});

describe("a question", () => {
  const BY_MEANING = "What do we know about the tenancy?";
  const FAILS = "Is a parking space included in the rent?";
  const find = async (question: string, patch = {}) => {
    const planned = b.aiPlan(question);
    await vi.advanceTimersByTimeAsync(1000);
    return b.aiSearch(question, { ...(await planned), ...patch });
  };

  it("finds by meaning what its words do not, and says how many", async () => {
    const words = await find(BY_MEANING);
    expect(words).toMatchObject({ byMeaning: 0, meaningFailed: null });
    showMeaning("ready");
    const found = await find(BY_MEANING);
    expect(found.byMeaning).toBeGreaterThan(0);
    expect(words.total).toBeGreaterThan(0);
    expect(found).toMatchObject({ total: words.total + found.byMeaning!, meaningFailed: null });
    expect(found.messages.map((m) => m.subject)).toContain("Keys for the new place");
  });

  it("never counts, sums or dates by meaning", async () => {
    const words = await find(BY_MEANING);
    showMeaning("ready");
    for (const operation of ["count", "latest", "extract"]) expect(await find(BY_MEANING, { operation })).toMatchObject({ total: words.total, byMeaning: 0 });
    expect((await find(BY_MEANING, { operation: "list" })).byMeaning).toBeGreaterThan(0);
  });

  it("keeps the filters", async () => {
    showMeaning("ready");
    const attached = await find(BY_MEANING, { hasAttachment: true });
    expect(attached.byMeaning).toBeGreaterThan(0);
    expect(attached.messages.map((m) => m.subject)).not.toContain("Keys for the new place");
    // The words find nothing from her, but the meaning does: nothing is loosened.
    expect(await find(BY_MEANING, { from: "Clara Vogt" })).toMatchObject({ total: 3, byMeaning: 3, loosened: [] });
    // Neither finds anything from him: the sender is dropped as ever, and then both are used.
    expect(await find(BY_MEANING, { from: "Marcus" })).toMatchObject({ byMeaning: 3, loosened: ["from"] });
  });

  it("uses the finished part while the first index is made", async () => {
    showMeaning("indexing");
    expect((await find(BY_MEANING)).byMeaning).toBeGreaterThan(0);
  });

  it("says why the words answered instead, when meaning fails", async () => {
    expect(await find(FAILS)).toMatchObject({ meaningFailed: null });
    showMeaning("ready");
    const found = await find(FAILS);
    expect(found).toMatchObject({ byMeaning: 0, meaningFailed: expect.stringMatching(/[^.]$/) });
    expect(found.total).toBeGreaterThan(0);
    expect(await find(FAILS, { operation: "count" })).toMatchObject({ meaningFailed: null });
    showMeaning("failed");
    expect((await find(BY_MEANING)).meaningFailed).toMatch(/[^.]$/);
  });
});
