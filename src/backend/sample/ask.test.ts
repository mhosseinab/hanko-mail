// Every state a question can end in, on the sample mail. Each test's question shows that state in `pnpm dev`.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AiAnswer, AiFound, SearchPlan } from "../../types";
import { sampleBackend as b } from "./index";
import { EMPTY_PLAN } from "../../lib/query";
import { neverSent } from "./askFind";
import { messages } from "./data";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const idOf = (subject: string) => messages.find((m) => m.subject === subject)!.id;
const find = async (question: string, patch: Partial<SearchPlan> = {}) => b.aiSearch(question, { ...(await planned(question)), ...patch });
/** Lets the sample model "think" until the promise settles. */
async function settled<T>(promise: Promise<T>): Promise<T> {
  promise.catch(() => undefined);
  await vi.advanceTimersByTimeAsync(20_000);
  return promise;
}
const planned = (...args: Parameters<typeof b.aiPlan>) => settled(b.aiPlan(...args));
const ask = async (question: string, plan?: SearchPlan) => settled(b.aiRun({ kind: "ask", question, plan: plan ?? (await planned(question)) }));
const readAll = async (question: string, plan: SearchPlan, token = "t") => {
  const { ids } = await b.aiReadAllPreview(question, plan);
  return settled(b.aiReadAll(question, plan, ids, token));
};
const subjects = (f: AiFound) => f.messages.map((m) => m.subject);

describe("what a question asks for", () => {
  it.each([
    ["How many invoices came from Harbour Print?", "count"],
    ["Which mails are unread?", "list"],
    ["What came in this week?", "list"],
    ["What is the latest message from Marcus?", "latest"],
    ["Which invoices are due?", "extract"],
    ["What is due?", "answer"],
    ["What was agreed last week?", "answer"],
  ])("%s → %s", async (question, operation) => expect((await planned(question)).operation).toBe(operation));

  it("reads senders, days and marks out of the question", async () => {
    expect(await planned("Which unread mails from Lena came in this week with an attachment?")).toMatchObject({ from: "Lena", after: "2026-12-07", before: "", unread: true, hasAttachment: true, words: [] });
    expect(await planned("Show mail from yesterday")).toMatchObject({ from: "", after: "2026-12-09", before: "2026-12-09" });
    expect(await planned("Welche Verträge für Zürich?")).toMatchObject({ words: expect.arrayContaining(["verträge", "zürich"]) });
  });

  it("understands a follow-up by the question before it", async () => {
    expect(await planned("And from Studio North?", ["How many invoices came from Harbour Print?"])).toMatchObject({ operation: "count", from: "Studio North", words: expect.arrayContaining(["invoice"]) });
  });
});

describe("what this computer finds by itself", () => {
  it("a count: How many invoices came from Harbour Print?", async () => {
    const found = await find("How many invoices came from Harbour Print?");
    expect(found).toMatchObject({ total: 15, heldBack: 0, loosened: [] });
  });

  it("a list, newest first: Which mails are unread?", async () => {
    const found = await find("Which mails are unread?");
    expect(found.total).toBe(messages.filter((m) => m.unread).length);
    expect(found.messages.map((m) => m.date)).toEqual([...found.messages.map((m) => m.date)].sort((x, y) => y - x));
  });

  it("the latest: What is the latest message from Marcus?", async () => {
    expect(subjects(await find("What is the latest message from Marcus?"))[0]).toBe("Coffee next week?");
  });

  it("a dropped sender: Which mails from Acme mention an invoice?", async () => {
    const found = await find("Which mails from Acme mention an invoice?");
    expect(found).toMatchObject({ loosened: ["from"], plan: { from: "" } });
    expect(found.total).toBeGreaterThan(12);
  });

  it("filters are dropped in order, and marks never", async () => {
    const plan = { ...(await planned("invoice")), operation: "list" as const, from: "Acme", to: "Nobody", after: "2030-01-01" };
    expect((await b.aiSearch("invoice", plan)).loosened).toEqual(["from", "to", "dates"]);
    expect(await b.aiSearch("invoice", { ...plan, flagged: true })).toMatchObject({ total: 0, loosened: [], plan: { from: "Acme", flagged: true } });
  });

  it.each(["count", "latest"] as const)("a %s keeps every filter, so nothing stays nothing", async (operation) => {
    const plan = { ...(await planned("invoice")), operation, from: "Acme" };
    expect(await b.aiSearch("invoice", plan)).toMatchObject({ total: 0, loosened: [], plan: { from: "Acme" } });
  });

  it("nothing: Which mails from Acme are flagged?", async () => {
    expect((await find("Which mails from Acme are flagged?")).total).toBe(0);
    expect((await b.aiSearch("", await planned(""))).total).toBe(0);
  });

  it("counts the messages without text inside the filters only", async () => {
    expect((await find("How many invoices came from Harbour Print?")).withoutText).toBe(1);
    expect((await find("Which mails are unread?")).withoutText).toBe(0);
  });

  it("keeps a question to the conversation it is about", async () => {
    const messageId = idOf("Launch checklist — final review");
    const found = await b.aiSearch("What are the dates?", { ...(await planned("")), messageId });
    expect(found.total).toBe(3);
    expect(found.messages.every((m) => /Launch checklist/.test(m.subject))).toBe(true);
  });
});

describe("an answer", () => {
  it("rests on six of the messages that match: What did Northline write about the delivery?", async () => {
    const answer = await ask("What did Northline write about the delivery?");
    expect(answer).toMatchObject({ read: 6, matching: 14, requests: 1, incomplete: null });
    expect(answer.checks).toHaveLength(6);
    expect(answer.checks.every((c) => c.confirmed)).toBe(true);
  });

  it("has a quote that is not in the mail: What was agreed at the kick-off?", async () => {
    expect((await ask("What was agreed at the kick-off?")).checks.map((c) => c.confirmed)).toContain(false);
  });

  it("names no source: Is anything urgent about the launch?", async () => {
    const answer = await ask("Is anything urgent about the launch?");
    expect(answer.text).not.toMatch(/\[\d/);
    expect(answer.sources.length).toBeGreaterThan(0);
  });

  it("is held back when only mail on the never-send list matches: Where is my hotel booking?", async () => {
    const question = "Where is my hotel booking?";
    expect(await find(question)).toMatchObject({ total: 1, heldBack: 1 });
    const answer = await ask(question);
    expect(answer).toMatchObject({ text: "", sources: [], read: 0 });
    expect(answer.held).toBeTruthy();
  });

  it("is held back, with the reason, when the open message is on the never-send list", async () => {
    const messageId = messages.find((m) => neverSent(m))!.id;
    expect((await ask("What are the dates?", { ...EMPTY_PLAN, messageId })).held).toContain("never-send list");
  });

  it("goes out with names and addresses as placeholders", async () => {
    const question = "What did jo@acme.example write to Lena Meyer about the checklist?";
    const { text, hidden } = await b.aiPreview({ kind: "ask", question, plan: await planned(question) });
    expect(text).not.toMatch(/Lena Meyer|@/);
    expect(hidden).toEqual(expect.arrayContaining([expect.objectContaining({ value: "Lena Meyer" }), { placeholder: "[EMAIL_1]", value: "jo@acme.example" }]));
  });

  it("works for the other requests, with nothing to check", async () => {
    expect(await settled(b.aiRun({ kind: "rewrite", text: "Hi", instruction: "Shorter", context: "Hi" }))).toMatchObject({ checks: [], rows: [], totals: [], incomplete: null });
  });
});

describe("a table: Which invoices are due?", () => {
  const question = "Which invoices are due?";
  const cents = (a: AiAnswer, currency: string | null) => a.rows.filter((r) => r.confirmed && r.currency === currency).reduce((n, r) => n + Number(r.amount!.replace(".", "")), 0);

  it("sorts by due date and leaves what could not be confirmed out of the totals", async () => {
    const plan = await planned(question);
    expect((await b.aiSearch(question, plan)).heldBack).toBe(2);
    const answer = await ask(question, plan);
    expect(answer).toMatchObject({ read: 6, matching: 15, requests: 1 });
    const due = answer.rows.map((r) => r.due ?? "9999");
    expect(due).toEqual([...due].sort());
    expect(answer.rows.some((r) => !r.confirmed && r.source > 0)).toBe(true);
    expect(answer.rows.filter((r) => r.source === 0)).toEqual([expect.objectContaining({ confirmed: false })]);
    expect(answer.totals.find((t) => t.currency === "EUR")!.amount.replace(".", "")).toBe(String(cents(answer, "EUR")));
  });

  it("reads all of them: totals for each currency, one without a known currency", async () => {
    const plan = await planned(question);
    const progress: number[] = [];
    const off = b.onAiProgress((p) => p.token === "all" && progress.push(p.read));
    const answer = await readAll(question, plan, "all");
    off();
    expect(progress).toEqual([6, 12, 15]);
    expect(answer).toMatchObject({ read: 15, matching: 15, requests: 3, incomplete: null });
    expect(answer.totals.map((t) => t.currency).sort()).toEqual(["", "EUR", "USD"]);
    expect(answer.totals.find((t) => t.currency === "EUR")!.amount.replace(".", "")).toBe(String(cents(answer, "EUR")));
    expect(answer.rows.some((r) => r.amount === null)).toBe(true);
    expect(answer.rows.some((r) => r.due === null)).toBe(true);
    for (const r of answer.rows.filter((r) => r.source > 0)) expect(answer.sources[r.source - 1].subject).toBe(r.what);
  });
});

describe("reading every message", () => {
  const question = "What did Northline write about the delivery?";

  it("says first what would be sent, and sends nothing", async () => {
    const before = (await b.aiRequests(500)).sent;
    const preview = await b.aiReadAllPreview("Which invoices are due?", await planned("Which invoices are due?"));
    expect(preview).toMatchObject({ requests: 3, heldBack: 2, withoutText: 1 });
    expect(preview.ids).toHaveLength(15);
    expect(preview.text).toContain("[15]");
    expect(preview.text).not.toContain("harbourprint.example");
    expect((await b.aiRequests(500)).sent).toBe(before + 1); // the plan's own request
  });

  it("ends early when the model fails, and keeps what was read", async () => {
    const answer = await readAll(question, await planned(question));
    expect(answer).toMatchObject({ read: 12, matching: 14 });
    expect(answer.incomplete).toBeTruthy();
    expect(answer.sources).toHaveLength(12);
  });

  it("words the answer from all of them, with one more request: What is in the mail from Harbour Print?", async () => {
    const q = "What is in the mail from Harbour Print?";
    const plan = await planned(q);
    expect((await b.aiReadAllPreview(q, plan)).requests).toBe(4);
    expect(await readAll(q, plan)).toMatchObject({ read: 14, matching: 14, requests: 4, incomplete: null });
  });

  it("stops on the way and returns what was read; before anything was read it rejects", async () => {
    const plan = await planned(question);
    const { ids } = await b.aiReadAllPreview(question, plan);
    const early = b.aiReadAll(question, plan, ids, "early");
    void b.aiStop("early");
    await expect(early).rejects.toBe("Stopped.");
    const late = b.aiReadAll(question, plan, ids, "late");
    await vi.advanceTimersByTimeAsync(700);
    void b.aiStop("late");
    expect(await late).toMatchObject({ read: 6, matching: 14, incomplete: "Stopped." });
  });

  it("leaves out a message kept back since the confirmation", async () => {
    const q = "Which invoices are due?";
    const plan = await planned(q);
    const held = (await b.aiSearch(q, plan)).messages.find((m) => neverSent(messages.find((x) => x.id === m.id)!))!.id;
    const { ids } = await b.aiReadAllPreview(q, plan);
    const answer = await settled(b.aiReadAll(q, plan, [held, ...ids], "held"));
    expect(answer.sources.map((m) => m.id)).toEqual(ids);
  });

  it("refuses messages the question does not find", async () => {
    const plan = await planned(question);
    await expect(settled(b.aiReadAll(question, plan, [idOf("Coffee next week?")], "x"))).rejects.toBeTruthy();
  });
});

describe("stopping a request", () => {
  it("rejects with exactly Stopped., and its text stays in the list without an answer time", async () => {
    const plan = await planned("What was agreed at the kick-off?");
    const answer = b.aiRun({ kind: "ask", question: "What was agreed at the kick-off?", plan }, undefined, "stop-me");
    void b.aiStop("stop-me");
    await expect(answer).rejects.toBe("Stopped.");
    const [last] = (await b.aiRequests(1)).list;
    expect(last).toMatchObject({ kind: "ask", result: "sent", tookMs: null });
    expect((await b.aiRequest(last.id))?.text).toContain("What was agreed at the kick-off?");
  });

  it("knows nothing of an unknown token and does not mind", async () => {
    await expect(b.aiStop("nobody")).resolves.toBeUndefined();
  });
});
