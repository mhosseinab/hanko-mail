// A question in the sample backend, as the engine answers it: two requests, the steps between them, and
// a review before each. Each test's question shows that state in `pnpm dev`.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AiReview, AiStep } from "../../types";
import { messages } from "./data";
import { sampleBackend as b } from "./index";
import { settings } from "./state";

beforeEach(() => void (vi.useFakeTimers(), settings.set("ai_preview", "off")));
afterEach(() => void (vi.useRealTimers(), settings.delete("ai_preview")));

const idOf = (subject: string) => messages.find((m) => m.subject === subject)!.id;
const later = () => vi.advanceTimersByTimeAsync(20_000);

function start(question: string, messageId: number | null = null, token = "t") {
  const steps: AiStep[] = [];
  const reviews: AiReview[] = [];
  const answer = b.aiAsk(question, messageId, [], token, { step: (s) => void steps.push(s), review: (r) => void reviews.push(r) });
  answer.catch(() => undefined);
  return { steps, reviews, answer };
}
async function ask(question: string, messageId: number | null = null) {
  const { answer, ...heard } = start(question, messageId);
  await later();
  return { ...heard, answer: await answer };
}

describe("an answer", () => {
  it("rests on messages it names: What did Northline write about the delivery?", async () => {
    const { answer, steps } = await ask("What did Northline write about the delivery?");
    expect(answer.sources[0].fromName).toMatch(/Northline/);
    expect(answer.text).toContain("[1]");
    expect(answer.requests).toBe(2);
    expect(steps.map((s) => [s.n, s.tool, s.done])).toEqual([[1, "sql", false], [1, "sql", true], [2, "open", false], [2, "open", true]]);
  });

  it("keeps a question to the conversation it is about", async () => {
    const { answer } = await ask("What are the dates?", idOf("Launch checklist — final review"));
    expect(answer.sources).toHaveLength(3);
    expect(answer.sources.every((m) => /Launch checklist/.test(m.subject))).toBe(true);
  });

  it("names no source: Is anything urgent about the launch?", async () => {
    expect((await ask("Is anything urgent about the launch?")).answer).toMatchObject({ sources: [], text: expect.not.stringMatching(/\[\d/) });
  });

  it("counts mail on the never-send list, and shows nothing of it: Where is my hotel booking?", async () => {
    expect((await ask("Where is my hotel booking?")).answer).toMatchObject({ text: "", sources: [], leftOut: 1 });
  });

  it("goes out with names and addresses as placeholders", async () => {
    const { answer } = await ask("What did jo@acme.example write to Lena Meyer about the checklist?");
    expect((await b.aiRequest(answer.requestId))!.text).not.toMatch(/Lena Meyer|@/);
  });
});

describe("the review", () => {
  beforeEach(() => void settings.set("ai_preview", "on"));

  it("waits before each request, the first with the question alone", async () => {
    const { reviews, steps, answer } = start("What did Northline write about the delivery?");
    await later();
    expect(reviews.map((r) => r.number)).toEqual([1]);
    expect(reviews[0].text).toContain("What did");
    expect(steps).toEqual([]);
    await b.aiAllow("t", 1);
    await later();
    expect(reviews.map((r) => r.number)).toEqual([1, 2]);
    expect(reviews[1].text).toContain("What was found");
    await b.aiAllow("t", 2);
    await later();
    expect((await answer).text).toContain("[1]");
  });

  it("is not shown again once the rest is allowed", async () => {
    const { reviews, answer } = start("What did Northline write about the delivery?");
    await later();
    await b.aiAllow("t");
    await later();
    await answer;
    expect(reviews).toHaveLength(1);
  });

  it("ends with the question", async () => {
    const { answer } = start("What did Northline write about the delivery?");
    await later();
    await b.aiStop("t");
    await expect(answer).rejects.toBe("Stopped.");
  });
});

it("stops while the model works, and a token that is not running is no mistake", async () => {
  const { answer } = start("What did Northline write about the delivery?");
  await vi.advanceTimersByTimeAsync(0);
  await b.aiStop("t");
  await expect(answer).rejects.toBe("Stopped.");
  await expect(b.aiStop("unknown")).resolves.toBeUndefined();
});
