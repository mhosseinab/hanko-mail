// @vitest-environment jsdom
// A question whose answer needs every match, as a sum does: what is read without asking, and what waits for a yes.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import { EMPTY_PLAN } from "../lib/query";
import type { AiAnswer, AiFound, AiReadAll, SearchPlan } from "../types";
import { createAppStore } from "./index";

const answer = (patch: Partial<AiAnswer> = {}): AiAnswer => ({ text: "I found 14 amounts.", subject: null, requestId: 1, held: null, sources: [], remembered: [], forgotten: [], tookMs: 5, checks: [], rows: [], totals: [], read: 14, matching: 14, requests: 3, incomplete: null, ...patch });
const foundBy = (plan: SearchPlan, total: number): AiFound => ({ plan, total, messages: [], heldBack: 0, withoutText: 0, filesUnread: 0, loosened: [], byMeaning: 0, meaningFailed: null });
const ids = (n: number) => Array.from({ length: n }, (_, i) => i + 1);
const all = (n: number): AiReadAll => ({ host: "h", instruction: "", ids: ids(n), requests: Math.ceil(n / 6), heldBack: 0, withoutText: 0, text: "t", hidden: [] });

const QUESTION = "How much did I pay Northline?";
const open = (settings: Record<string, string> = {}) => {
  const store = createAppStore();
  store.setState({ settings: { ai_preview: "off", ...settings } });
  return { s: store.getState, turn: () => store.getState().chat[0] };
};
/** `n` messages match, and all of them can be read. */
const match = (n: number) => {
  vi.spyOn(backend, "aiSearch").mockImplementation(async (_q, plan) => foundBy(plan, n));
  preview.mockResolvedValue(all(n));
};
let preview: MockInstance<typeof backend.aiReadAllPreview>;
let read: MockInstance<typeof backend.aiReadAll>;
let run: MockInstance<typeof backend.aiRun>;
let stop: MockInstance<typeof backend.aiStop>;
beforeEach(() => {
  vi.spyOn(backend, "aiPlan").mockImplementation(async () => ({ ...EMPTY_PLAN, operation: "extract" }));
  preview = vi.spyOn(backend, "aiReadAllPreview");
  read = vi.spyOn(backend, "aiReadAll").mockImplementation(async () => answer());
  run = vi.spyOn(backend, "aiRun").mockImplementation(async () => answer({ text: "Six.", read: 6, requests: 1 }));
  stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  match(14);
});
afterEach(() => void vi.restoreAllMocks());

describe("amounts in more messages than one request holds", () => {
  it.each([7, 100])("are read from all %i of them, and from no six before that", async (n) => {
    match(n);
    const { s, turn } = open();
    await s().askHanko(QUESTION);
    expect(run).not.toHaveBeenCalled();
    expect(read).toHaveBeenCalledTimes(1);
    expect(read.mock.lastCall?.slice(0, 3)).toEqual([QUESTION, expect.objectContaining({ operation: "extract" }), ids(n)]);
    expect(turn()).toMatchObject({ busy: false, reading: null, readAll: null, readEvery: true, outdated: false, result: { read: 14 } });
  });

  it.each([["more than 100 match", 101, {}], ["requests are reviewed", 14, { ai_preview: "on" }]] as const)("wait for a yes when %s", async (_why, n, settings) => {
    match(n);
    const { s, turn } = open(settings);
    await s().askHanko(QUESTION);
    expect([run, read].map((f) => f.mock.calls.length)).toEqual([0, 0]);
    expect(turn()).toMatchObject({ busy: false, step: null, result: null, readAll: { ids: ids(n) } });
    await s().confirmReadAll(turn().id);
    expect(turn()).toMatchObject({ readAll: null, result: { read: 14 } });
  });

  it("are read from the best six only where reading more was switched off", async () => {
    const { s, turn } = open({ ai_read_more: "off" });
    await s().askHanko(QUESTION);
    expect([preview, read].map((f) => f.mock.calls.length)).toEqual([0, 0]);
    expect(turn()).toMatchObject({ result: { text: "Six." } });
  });

  it("go in one request when six or fewer can be read", async () => {
    preview.mockResolvedValue(all(6));
    const { s, turn } = open();
    await s().askHanko(QUESTION);
    expect(read).not.toHaveBeenCalled();
    expect(turn()).toMatchObject({ result: { text: "Six." } });
  });
});

it("a question that needs no total is answered from the best matches", async () => {
  vi.spyOn(backend, "aiPlan").mockImplementation(async () => EMPTY_PLAN);
  const { s } = open();
  await s().askHanko("Where is the Q3 report?");
  expect(preview).not.toHaveBeenCalled();
  expect(run).toHaveBeenCalledTimes(1);
});

describe("stopping", () => {
  it("while the messages are read keeps the question and what was read", async () => {
    let finish!: (a: AiAnswer) => void;
    read.mockImplementation(() => new Promise((res) => (finish = res)));
    const { s, turn } = open();
    const asking = s().askHanko(QUESTION);
    await vi.waitFor(() => expect(turn().reading).toEqual({ read: 0, total: 14 }));
    s().stopHanko();
    expect(stop).toHaveBeenCalledWith(read.mock.lastCall![3]);
    finish(answer({ read: 6, incomplete: "Stopped." }));
    await asking;
    expect(turn()).toMatchObject({ reading: null, result: { read: 6, incomplete: "Stopped." } });
  });

  it("before that sends nothing", async () => {
    let show!: (a: AiReadAll) => void;
    preview.mockImplementation(() => new Promise((res) => (show = res)));
    const { s } = open();
    const asking = s().askHanko(QUESTION);
    await vi.waitFor(() => expect(preview).toHaveBeenCalled());
    s().stopHanko();
    show(all(14));
    await asking;
    expect(s().chat).toEqual([]);
    expect(read).not.toHaveBeenCalled();
  });
});

it("asked again with other filters, the older answer is not shown as the new one", async () => {
  const { s, turn } = open();
  await s().askHanko(QUESTION);
  await s().editPlan(turn().id, { unread: true });
  match(101);
  await s().reask(turn().id);
  expect(turn()).toMatchObject({ busy: false, outdated: false, result: null, readAll: { ids: ids(101) } });
});

describe("the search box", () => {
  it("reads every match as well", async () => {
    const { s } = open();
    await s().ask(QUESTION);
    expect(read.mock.lastCall?.[2]).toEqual(ids(14));
    expect(run).not.toHaveBeenCalled();
    expect(s().answer).toMatchObject({ busy: false, result: { read: 14 } });
  });

  it("has nowhere to ask, so it answers from the best six when a yes is needed", async () => {
    match(101);
    const { s } = open();
    await s().ask(QUESTION);
    expect(read).not.toHaveBeenCalled();
    expect(s().answer).toMatchObject({ result: { text: "Six.", read: 6 } });
  });
});
