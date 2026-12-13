// @vitest-environment jsdom
// Reading every matching message, and what can be done with an answer afterwards.
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { backend } from "../backend";
import { messages } from "../backend/sample/data";
import { EMPTY_PLAN } from "../lib/query";
import type { AiAnswer, AiProgress, AiReadAll } from "../types";
import type { Turn } from "./assistant";
import * as cache from "./cache";
import { createAppStore } from "./index";

const answer = (patch: Partial<AiAnswer> = {}): AiAnswer => ({ text: "Six.", subject: null, requestId: 1, held: null, sources: [], remembered: [], forgotten: [], tookMs: 5, checks: [], rows: [], totals: [], read: 6, matching: 14, requests: 1, incomplete: null, ...patch });
const preview: AiReadAll = { host: "h", instruction: "", ids: [4, 5, 6], requests: 1, heldBack: 0, withoutText: 0, text: "t", hidden: [] };
const turnOf = (patch: Partial<Turn> = {}): Turn => ({ id: 1, question: "When?", messageId: null, step: null, plan: EMPTY_PLAN, found: null, result: answer(), failed: null, outdated: false, busy: false, reading: null, readAll: null, ...patch });

const open = (patch: Partial<Turn> = {}) => {
  const store = createAppStore();
  store.setState({ settings: { ai_preview: "off" }, chat: [turnOf(patch)] });
  return { store, s: store.getState, turn: () => store.getState().chat[0] };
};
let finish: (a: AiAnswer) => void;
let fail: (reason: unknown) => void;
let progress: (p: AiProgress) => void;
let read: MockInstance<typeof backend.aiReadAll>;
let stop: MockInstance<typeof backend.aiStop>;
const off = vi.fn();
beforeEach(() => {
  off.mockClear();
  vi.spyOn(backend, "aiReadAllPreview").mockResolvedValue(preview);
  vi.spyOn(backend, "onAiProgress").mockImplementation((l) => ((progress = l), off));
  vi.spyOn(backend, "aiSearch").mockImplementation(async (_q, plan) => ({ plan, total: 0, messages: [], heldBack: 0, withoutText: 0, filesUnread: 0, loosened: [], byMeaning: 0, meaningFailed: null }));
  stop = vi.spyOn(backend, "aiStop").mockResolvedValue(undefined);
  read = vi.spyOn(backend, "aiReadAll").mockImplementation(() => new Promise((res, rej) => ((finish = res), (fail = rej))));
});
afterEach(() => void vi.restoreAllMocks());

describe("reading every message", () => {
  it("waits for the user's word, also when the review is off", async () => {
    const { s, turn } = open();
    await s().prepareReadAll(1);
    expect(turn().readAll).toEqual(preview);
    expect(read).not.toHaveBeenCalled();
    s().cancelReadAll(1);
    expect(turn().readAll).toBeNull();
    await s().confirmReadAll(1); // nothing confirmed, nothing sent
    expect(read).not.toHaveBeenCalled();
  });

  it("shows how far it is beside the first answer, and passes every value on as it came", async () => {
    const { s, turn } = open();
    await s().prepareReadAll(1);
    const reading = s().confirmReadAll(1);
    const token = read.mock.lastCall![3]!;
    expect(read.mock.lastCall!.slice(0, 3)).toEqual(["When?", EMPTY_PLAN, [4, 5, 6]]);
    expect(turn()).toMatchObject({ readAll: null, reading: { read: 0, total: 3 }, result: { text: "Six." } });
    progress({ token: "another", read: 1, total: 9 });
    progress({ token, read: 2, total: 3 });
    expect(turn().reading).toEqual({ read: 2, total: 3 });
    const full = answer({ rows: [{ source: 0, what: "Fee", amount: "1.00", currency: null, due: null, quote: "", confirmed: false }], totals: [{ currency: "", amount: "45.00" }] });
    finish(full);
    await reading;
    expect(turn()).toMatchObject({ reading: null, result: full });
    expect(off).toHaveBeenCalledTimes(1);
  });

  it("stopped on the way, the question stays with what was read", async () => {
    const { s, turn } = open();
    await s().prepareReadAll(1);
    const reading = s().confirmReadAll(1);
    s().stopHanko();
    expect(stop).toHaveBeenCalledWith(read.mock.lastCall![3]);
    finish(answer({ text: "Twelve.", read: 12, incomplete: "Stopped." }));
    await reading;
    expect(turn()).toMatchObject({ reading: null, result: { text: "Twelve.", incomplete: "Stopped." } });
  });

  it.each([["Stopped.", null], ["The server said no.", "The server said no."]])("keeps the first answer when nothing was read: %s", async (reason, failed) => {
    const { s, turn } = open();
    await s().prepareReadAll(1);
    const reading = s().confirmReadAll(1);
    fail(reason);
    await reading;
    expect(turn()).toMatchObject({ reading: null, failed, result: { text: "Six." } });
  });

  it("a changed filter drops the confirmation, one on its way, and a reading", async () => {
    const { s, turn } = open();
    await s().prepareReadAll(1);
    await s().editPlan(1, { unread: true });
    expect(turn().readAll).toBeNull();
    const preparing = s().prepareReadAll(1);
    await Promise.all([s().editPlan(1, { unread: false }), preparing]);
    expect(turn().readAll).toBeNull();
    await s().prepareReadAll(1);
    const reading = s().confirmReadAll(1);
    await s().editPlan(1, { flagged: true });
    finish(answer({ text: "late" }));
    await reading;
    expect(stop).toHaveBeenCalledWith(read.mock.lastCall![3]);
    expect(turn()).toMatchObject({ reading: null, outdated: true, result: { text: "Six." } });
  });
});

describe("using an answer", () => {
  const lena = messages.find((m) => m.subject === "Launch checklist — final review")!;

  it("opens a reply with the answer as the note; only the user's word sends it", async () => {
    const { store, s } = open({ messageId: lena.id, result: answer({ text: "Send it by Friday. [1]" }) });
    const run = vi.spyOn(backend, "aiRun").mockResolvedValue(answer({ text: "Dear Lena" }));
    const send = vi.spyOn(backend, "sendMessage");
    store.setState({ accounts: await backend.listAccounts() });
    await s().draftFromAnswer(1);
    expect(s().draft).toMatchObject({ isReply: true, replyTo: { id: lena.id } });
    expect(s().aiNote).toBe("Send it by Friday.");
    expect(run).not.toHaveBeenCalled();
    await s().startRewrite(s().aiNote, "Custom");
    expect(run.mock.lastCall?.[0]).toMatchObject({ kind: "reply", messageId: lena.id, note: "Send it by Friday.", warned: false });
    expect(send).not.toHaveBeenCalled();
    s().closeCompose();
    expect(s().aiNote).toBe("");
  });

  it("says so when the message the reply is for carries a warning, as the reading pane would", async () => {
    const { store, s } = open({ messageId: lena.id });
    const run = vi.spyOn(backend, "aiRun").mockResolvedValue(answer());
    vi.spyOn(cache, "load").mockResolvedValue({ detail: { ...lena, fromName: "billing@bank.example" } } as never);
    store.setState({ accounts: await backend.listAccounts() });
    await s().draftFromAnswer(1);
    await s().startRewrite(s().aiNote, "Custom");
    expect(run.mock.lastCall?.[0]).toMatchObject({ kind: "reply", warned: true, allowed: false });
  });

  it("is a reply to the first message cited when all mail was asked", async () => {
    const other = messages.find((m) => m.subject === "Release notes are approved")!;
    const { store, s } = open({ result: answer({ text: "Approved. [2]", sources: [lena, other].map((m) => ({ ...m, file: null, page: null })) }) });
    store.setState({ accounts: await backend.listAccounts() });
    await s().draftFromAnswer(1);
    expect(s().draft?.replyTo?.id).toBe(other.id);
  });

  it("puts the filters in the search box", () => {
    const { s } = open({ plan: { ...EMPTY_PLAN, words: ["invoice"], from: "Harbour Print", before: "2026-12-05", unread: true } });
    s().openAsSearch(1);
    expect(s().query).toBe('from:"Harbour Print" before:2026-12-06 is:unread invoice');
    expect(s().answer).toBeNull();
  });
});
